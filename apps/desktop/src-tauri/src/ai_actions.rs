//! AI text actions (T-084): run one action with streamed output, cancel it, and keep
//! the result in `ai_results` for the transcript or note it came from.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use sayai_ai::{AiEvent, AiProvider, AiRegistry, TextActionRequest, DEFAULT_MAX_OUTPUT_TOKENS};
use sayai_core::ai::{TextAction, TokenUsage};
use sayai_core::domain::ProcessingLocation;
use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::events::{AiCompleted, AiDelta, AiFailed, AI_COMPLETED, AI_DELTA, AI_FAILED};
pub use sayai_core::ipc::{AiResult, RunTextActionArgs};
use sayai_core::prompts;
use sayai_store::repo::notes::{self as store, AiResultRow};
use sayai_store::Connection;
use tauri::{AppHandle, Emitter, State};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::ai_providers::{self, model_for, row_location};
use crate::app_db::Db;
use crate::model_root::SettingsState;
use crate::policy::PolicyGate;

/// Longest text an action accepts (about 2 hours of speech).
pub const MAX_ACTION_CHARS: usize = 200_000;

/// Running actions by request id, so they can be cancelled.
#[derive(Default)]
pub struct RunningActions(Mutex<HashMap<String, CancellationToken>>);

impl RunningActions {
    fn add(&self, id: &str) -> CancellationToken {
        let t = CancellationToken::new();
        self.0
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .insert(id.to_string(), t.clone());
        t
    }

    fn remove(&self, id: &str) {
        self.0.lock().unwrap_or_else(|p| p.into_inner()).remove(id);
    }

    /// Cancels a running action; unknown ids are ignored.
    pub fn cancel(&self, id: &str) -> bool {
        match self.0.lock().unwrap_or_else(|p| p.into_inner()).get(id) {
            Some(t) => {
                t.cancel();
                true
            }
            None => false,
        }
    }
}

/// Where the streamed output goes (Tauri events in the app, a recorder in tests).
pub trait ActionSink: Send + Sync {
    fn delta(&self, ev: AiDelta);
    fn completed(&self, ev: AiCompleted);
    fn failed(&self, ev: AiFailed);
}

struct TauriActionSink(AppHandle);

impl ActionSink for TauriActionSink {
    fn delta(&self, ev: AiDelta) {
        let _ = self.0.emit(AI_DELTA, ev);
    }
    fn completed(&self, ev: AiCompleted) {
        let _ = self.0.emit(AI_COMPLETED, ev);
    }
    fn failed(&self, ev: AiFailed) {
        let _ = self.0.emit(AI_FAILED, ev);
    }
}

fn invalid(msg: &str) -> SayAIError {
    SayAIError::new(ErrorCode::SettingsInvalid, msg)
}

/// Checks the arguments that don't need the database.
pub fn validate(args: &RunTextActionArgs) -> Result<(), SayAIError> {
    if args.text.trim().is_empty() {
        return Err(invalid("There is no text to work on."));
    }
    if args.text.len() > MAX_ACTION_CHARS {
        return Err(invalid("That text is too long for one AI action."));
    }
    match (args.source_type.as_deref(), args.source_id.as_deref()) {
        (None, None) => {}
        (Some("transcript" | "note"), Some(id)) if !id.trim().is_empty() => {}
        _ => {
            return Err(invalid(
                "source must be a transcript or a note, with its id",
            ))
        }
    }
    // Rewrite/Custom need instructions; prompts::build reports it.
    prompts::build(args.action, "x", args.instructions.as_deref(), None).map(|_| ())
}

/// A finished action, ready to be saved.
pub struct Outcome {
    pub text: String,
    pub usage: Option<TokenUsage>,
}

/// Streams one action into `sink` deltas. Returns the result, `None` when cancelled.
pub async fn execute(
    provider: &dyn AiProvider,
    request_id: &str,
    req: TextActionRequest,
    sink: &dyn ActionSink,
    cancel: CancellationToken,
) -> Result<Option<Outcome>, SayAIError> {
    let (tx, mut rx) = mpsc::channel(64);
    let run = provider.run(req, tx, cancel.clone());
    let forward = async {
        let mut streamed = String::new();
        while let Some(ev) = rx.recv().await {
            match ev {
                AiEvent::Delta { text } => {
                    streamed.push_str(&text);
                    sink.delta(AiDelta {
                        request_id: request_id.to_string(),
                        text,
                    });
                }
                AiEvent::Completed { text, usage } => {
                    let text = if text.is_empty() { streamed } else { text };
                    return Some(Ok(Outcome { text, usage }));
                }
                AiEvent::Error { error } => return Some(Err(error)),
            }
        }
        None
    };
    let (ran, got) = tokio::join!(run, forward);
    ran?;
    match got {
        Some(Ok(o)) if !cancel.is_cancelled() => Ok(Some(o)),
        Some(Err(e)) if !cancel.is_cancelled() => Err(e),
        _ => Ok(None),
    }
}

/// Saves a result for its transcript or note; returns its id.
#[allow(clippy::too_many_arguments)]
pub fn save_result(
    conn: &Connection,
    args: &RunTextActionArgs,
    provider_id: &str,
    model_id: &str,
    location: ProcessingLocation,
    outcome: &Outcome,
) -> Result<Option<String>, SayAIError> {
    let (Some(source_type), Some(source_id)) = (&args.source_type, &args.source_id) else {
        return Ok(None);
    };
    let template = prompts::build(args.action, "x", args.instructions.as_deref(), None)?.template;
    let id = uuid::Uuid::new_v4().to_string();
    store::insert(
        conn,
        &AiResultRow {
            id: id.clone(),
            source_type: source_type.clone(),
            source_id: source_id.clone(),
            action: args.action.as_str().into(),
            prompt_template: template,
            instructions: args.instructions.clone(),
            provider_id: provider_id.into(),
            model_id: model_id.into(),
            processing_location: if location == ProcessingLocation::Local {
                "local"
            } else {
                "cloud"
            }
            .into(),
            output_text: outcome.text.clone(),
            input_tokens: outcome.usage.map(|u| i64::from(u.input_tokens)),
            output_tokens: outcome.usage.map(|u| i64::from(u.output_tokens)),
            created_at: String::new(),
        },
    )?;
    Ok(Some(id))
}

fn parse_action(s: &str) -> Option<TextAction> {
    serde_json::from_value(serde_json::Value::String(s.to_string())).ok()
}

/// Saved results for a transcript or note, newest first. Rows with an unknown action
/// (from a newer SayAI) are skipped.
pub fn results_for(
    conn: &Connection,
    source_type: &str,
    source_id: &str,
) -> Result<Vec<AiResult>, SayAIError> {
    let rows = store::list_for_source(conn, source_type, source_id)?;
    Ok(rows
        .into_iter()
        .filter_map(|r| {
            Some(AiResult {
                action: parse_action(&r.action)?,
                processing_location: if r.processing_location == "local" {
                    ProcessingLocation::Local
                } else {
                    ProcessingLocation::Cloud
                },
                input_tokens: r.input_tokens.and_then(|n| u64::try_from(n).ok()),
                output_tokens: r.output_tokens.and_then(|n| u64::try_from(n).ok()),
                id: r.id,
                source_type: r.source_type,
                source_id: r.source_id,
                prompt_template: r.prompt_template,
                instructions: r.instructions,
                provider_id: r.provider_id,
                model_id: r.model_id,
                output_text: r.output_text,
                created_at: r.created_at,
            })
        })
        .collect())
}

fn lock(db: &Db) -> std::sync::MutexGuard<'_, Connection> {
    db.lock().unwrap_or_else(|p| p.into_inner())
}

/// Starts an action and returns its request id at once. Output arrives as
/// `ai_delta` events, then one `ai_completed` or `ai_failed` (nothing after a cancel).
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn run_text_action(
    app: AppHandle,
    db: State<'_, Db>,
    registry: State<'_, Arc<AiRegistry>>,
    policy: State<'_, Arc<PolicyGate>>,
    settings: State<'_, SettingsState>,
    running: State<'_, Arc<RunningActions>>,
    args: RunTextActionArgs,
) -> Result<String, SayAIError> {
    validate(&args)?;
    let s = settings.get();
    let provider_id = args
        .provider_id
        .clone()
        .or(s.active_ai_provider_id)
        .unwrap_or_else(|| ai_providers::OLLAMA_ID.to_string());
    let (provider, row) = {
        let conn = lock(&db);
        ai_providers::prepare(&conn, &registry, &policy, &provider_id, true)?
    };
    let model_id = args
        .model_id
        .clone()
        .filter(|m| !m.trim().is_empty())
        .unwrap_or_else(|| model_for(&row, args.action));
    let language = Some(s.language).filter(|l| l != "auto");
    let req = TextActionRequest {
        action: args.action,
        text: args.text.clone(),
        instructions: args.instructions.clone(),
        language,
        model_id: model_id.clone(),
        max_output_tokens: DEFAULT_MAX_OUTPUT_TOKENS,
    };
    let request_id = uuid::Uuid::new_v4().to_string();
    let cancel = running.add(&request_id);
    let (db, running, rid) = (Arc::clone(&db), Arc::clone(&running), request_id.clone());
    let location = row_location(&row);
    tauri::async_runtime::spawn(async move {
        let sink = TauriActionSink(app);
        match execute(provider.as_ref(), &rid, req, &sink, cancel).await {
            Ok(Some(outcome)) => {
                let saved = save_result(&lock(&db), &args, &row.id, &model_id, location, &outcome);
                match saved {
                    Ok(result_id) => sink.completed(AiCompleted {
                        request_id: rid.clone(),
                        text: outcome.text,
                        result_id,
                        usage: outcome.usage,
                    }),
                    Err(error) => sink.failed(AiFailed {
                        request_id: rid.clone(),
                        error,
                    }),
                }
            }
            Ok(None) => {} // cancelled
            Err(error) => sink.failed(AiFailed {
                request_id: rid.clone(),
                error,
            }),
        }
        running.remove(&rid);
    });
    Ok(request_id)
}

#[tauri::command]
pub fn cancel_text_action(running: State<'_, Arc<RunningActions>>, request_id: String) -> bool {
    running.cancel(&request_id)
}

#[tauri::command]
pub async fn list_ai_results(
    db: State<'_, Db>,
    source_type: String,
    source_id: String,
) -> Result<Vec<AiResult>, SayAIError> {
    let db = Arc::clone(&db);
    tauri::async_runtime::spawn_blocking(move || results_for(&lock(&db), &source_type, &source_id))
        .await
        .map_err(|e| SayAIError::new(ErrorCode::Internal, e.to_string()))?
}
