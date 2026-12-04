//! Model manager (T-037, ARCHITECTURE §8): download, cancel, list, activate, delete.
//!
//! One download at a time (MVP). The `model_installs` row is written only after the
//! downloader has verified and installed the file — never earlier (MOD-02). The active
//! model is the `artifactId` in the `whisper-local` provider config (API_CONTRACTS §2.2).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use sayai_core::catalogue::{Artifact, Catalogue};
use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::models_api::{
    InstalledBenchmark, InstalledModel, InstalledModelStatus, ModelDownloadProgress,
    ModelInstallState,
};
use sayai_models::download::{download, download_client, DownloadRequest, Progress};
use sayai_store::repo::{jobs, models, providers};
use sayai_store::Connection;
use serde_json::json;
use tokio_util::sync::CancellationToken;

/// Provider row that records which model whisper uses.
pub const WHISPER_PROVIDER_ID: &str = "whisper-local";

pub trait DownloadEvents: Send + Sync {
    fn progress(&self, event: &ModelDownloadProgress);
}

struct Running {
    job_id: String,
    cancel: CancellationToken,
}

pub struct ModelManager {
    db: Arc<Mutex<Connection>>,
    client: reqwest::Client,
    events: Arc<dyn DownloadEvents>,
    running: Mutex<Option<Running>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

fn failed(msg: &str) -> SayAIError {
    SayAIError::new(ErrorCode::ModelDownloadFailed, msg)
}

/// Downloads only artifacts with a verified hash and a size (SECURITY_PRIVACY §7).
fn downloadable(artifact: &Artifact) -> Result<String, SayAIError> {
    match &artifact.sha256 {
        Some(h) if artifact.size_bytes > 0 => Ok(h.clone()),
        _ => Err(failed("this model has no verified checksum yet")),
    }
}

impl ModelManager {
    pub fn new(
        db: Arc<Mutex<Connection>>,
        events: Arc<dyn DownloadEvents>,
    ) -> Result<Self, SayAIError> {
        Ok(Self {
            db,
            client: download_client()?,
            events,
            running: Mutex::new(None),
        })
    }

    fn emit(
        &self,
        job_id: &str,
        artifact: &Artifact,
        state: ModelInstallState,
        p: Option<Progress>,
        error: Option<SayAIError>,
    ) {
        if let Ok(conn) = self.db.lock() {
            if let Some(p) = p {
                let _ = jobs::update_progress(&conn, job_id, p.bytes_downloaded as i64);
            }
            let code = error.as_ref().map(|e| {
                serde_json::to_value(e.code)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_string))
                    .unwrap_or_default()
            });
            let _ = jobs::set_state(&conn, job_id, state.as_str(), code.as_deref());
        }
        self.events.progress(&ModelDownloadProgress {
            job_id: job_id.to_string(),
            artifact_id: artifact.id.clone(),
            state,
            bytes_downloaded: p.map_or(0, |p| p.bytes_downloaded),
            total_bytes: artifact.size_bytes,
            bytes_per_second: p.and_then(|p| p.bytes_per_second),
            eta_seconds: p.and_then(|p| p.eta_seconds),
            error,
        });
    }

    /// Registers a job and returns its id; the caller then runs [`Self::run`].
    /// Refuses while another download runs (MVP: one at a time).
    pub fn begin(
        &self,
        artifact: &Artifact,
        root: &Path,
    ) -> Result<(String, CancellationToken), SayAIError> {
        downloadable(artifact)?;
        let mut running = lock(&self.running);
        if running.is_some() {
            return Err(failed(
                "another model is downloading; wait for it or cancel it",
            ));
        }
        let job_id = uuid::Uuid::new_v4().to_string();
        jobs::create(
            &lock(&self.db),
            &job_id,
            &artifact.id,
            &root.to_string_lossy(),
            artifact.size_bytes as i64,
            None,
        )?;
        let cancel = CancellationToken::new();
        *running = Some(Running {
            job_id: job_id.clone(),
            cancel: cancel.clone(),
        });
        Ok((job_id, cancel))
    }

    /// Runs a job created by [`Self::begin`] to a terminal state and emits events.
    pub async fn run(
        &self,
        job_id: &str,
        artifact: &Artifact,
        catalogue_version: &str,
        root: &Path,
        free_bytes: Option<u64>,
        cancel: &CancellationToken,
    ) -> Result<PathBuf, SayAIError> {
        let result = self
            .run_inner(
                job_id,
                artifact,
                catalogue_version,
                root,
                free_bytes,
                cancel,
            )
            .await;
        let (state, error) = match &result {
            Ok(_) => (ModelInstallState::Ready, None),
            Err(e) if e.code == ErrorCode::DownloadCancelled => {
                (ModelInstallState::Cancelled, None)
            }
            Err(e) => (ModelInstallState::Failed, Some(e.clone())),
        };
        let last = result.as_ref().ok().map(|_| Progress {
            bytes_downloaded: artifact.size_bytes,
            total_bytes: artifact.size_bytes,
            bytes_per_second: None,
            eta_seconds: None,
        });
        self.emit(job_id, artifact, state, last, error);
        *lock(&self.running) = None;
        result
    }

    async fn run_inner(
        &self,
        job_id: &str,
        artifact: &Artifact,
        catalogue_version: &str,
        root: &Path,
        free_bytes: Option<u64>,
        cancel: &CancellationToken,
    ) -> Result<PathBuf, SayAIError> {
        let sha256 = downloadable(artifact)?;
        self.emit(
            job_id,
            artifact,
            ModelInstallState::CheckingSpace,
            None,
            None,
        );
        let (check_root, size) = (root.to_path_buf(), artifact.size_bytes);
        tokio::task::spawn_blocking(move || {
            sayai_models::preflight::preflight_download(&check_root, size, free_bytes)
        })
        .await
        .map_err(|e| SayAIError::new(ErrorCode::Internal, e.to_string()))??;

        let request = DownloadRequest {
            artifact_id: artifact.id.clone(),
            url: artifact.download_url.clone(),
            file_name: artifact.file_name.clone(),
            size_bytes: artifact.size_bytes,
            sha256: sha256.clone(),
            root: root.to_path_buf(),
        };
        self.emit(job_id, artifact, ModelInstallState::Downloading, None, None);
        let path = download(&self.client, &request, cancel, |p| {
            let state = if p.bytes_downloaded >= p.total_bytes {
                ModelInstallState::Verifying
            } else {
                ModelInstallState::Downloading
            };
            self.emit(job_id, artifact, state, Some(p), None);
        })
        .await?;

        // Verified and in place: only now does it count as installed.
        self.emit(job_id, artifact, ModelInstallState::Installing, None, None);
        models::insert(
            &lock(&self.db),
            &models::InstalledModelRow {
                artifact_id: artifact.id.clone(),
                catalogue_version: catalogue_version.to_string(),
                runtime_id: artifact.runtime_id.clone(),
                file_path: path.to_string_lossy().into_owned(),
                size_bytes: artifact.size_bytes as i64,
                sha256,
                status: "installed".into(),
                installed_at: String::new(),
                last_verified_at: None,
            },
        )?;
        Ok(path)
    }

    /// Cancels the running download (no-op if none, or a different job).
    pub fn cancel(&self, job_id: Option<&str>) {
        if let Some(r) = lock(&self.running).as_ref() {
            if job_id.is_none_or(|id| id == r.job_id) {
                r.cancel.cancel();
            }
        }
    }

    pub fn active_artifact(&self) -> Result<Option<String>, SayAIError> {
        Ok(
            providers::get(&lock(&self.db), WHISPER_PROVIDER_ID)?.and_then(|p| {
                p.config_json
                    .get("artifactId")
                    .and_then(|v| v.as_str())
                    .map(str::to_string)
            }),
        )
    }

    /// The active local model's file, or why it can't be used (STT-01, STT-02).
    pub fn active_model_file(&self) -> Result<(String, PathBuf), SayAIError> {
        let not_installed = || {
            SayAIError::new(
                ErrorCode::ModelNotInstalled,
                "No speech model is installed yet. Download one in Models, or choose an online provider.",
            )
            .with_action(sayai_core::error::ErrorAction::InstallModel)
        };
        let artifact = self.active_artifact()?.ok_or_else(not_installed)?;
        let row = models::get(&lock(&self.db), &artifact)?.ok_or_else(not_installed)?;
        let path = PathBuf::from(&row.file_path);
        if row.status != "installed" || !path.is_file() {
            return Err(SayAIError::new(
                ErrorCode::ModelFileMissing,
                "The model file is missing. Download it again in Models.",
            )
            .with_action(sayai_core::error::ErrorAction::InstallModel));
        }
        Ok((artifact, path))
    }

    pub fn list(&self) -> Result<Vec<InstalledModel>, SayAIError> {
        let active = self.active_artifact()?;
        let conn = lock(&self.db);
        models::list(&conn)?
            .into_iter()
            .map(|row| {
                let benchmark = models::latest_benchmark(&conn, &row.artifact_id)?.map(|b| {
                    InstalledBenchmark {
                        rtf: b.rtf,
                        backend: b.backend,
                        load_ms: b.load_ms.max(0) as u64,
                        measured_at: b.measured_at,
                    }
                });
                Ok(InstalledModel {
                    is_custom: custom::is_custom_id(&row.artifact_id),
                    is_active: active.as_deref() == Some(row.artifact_id.as_str()),
                    status: match row.status.as_str() {
                        "missing" => InstalledModelStatus::Missing,
                        "incompatible" => InstalledModelStatus::Incompatible,
                        _ => InstalledModelStatus::Installed,
                    },
                    artifact_id: row.artifact_id,
                    file_path: row.file_path,
                    size_bytes: row.size_bytes.max(0) as u64,
                    sha256: row.sha256,
                    installed_at: row.installed_at,
                    last_verified_at: row.last_verified_at,
                    benchmark,
                })
            })
            .collect()
    }

    /// Makes an installed model the one whisper loads.
    pub fn activate(&self, artifact_id: &str) -> Result<(), SayAIError> {
        let conn = lock(&self.db);
        let installed = models::get(&conn, artifact_id)?
            .filter(|m| m.status == "installed")
            .ok_or_else(|| {
                SayAIError::new(ErrorCode::ModelNotInstalled, "that model is not installed")
            })?;
        let config = json!({ "kind": "whisper_local", "artifactId": installed.artifact_id, "backend": "auto" });
        let existing = providers::get(&conn, WHISPER_PROVIDER_ID)?;
        let row = providers::ProviderConfigRow {
            id: WHISPER_PROVIDER_ID.into(),
            provider_type: "speech".into(),
            kind: "whisper_local".into(),
            display_name: "On this computer (Whisper)".into(),
            config_json: config,
            secret_ref: None,
            is_enabled: true,
            created_at: String::new(),
            updated_at: String::new(),
        };
        if existing.is_some() {
            providers::update(&conn, &row)
        } else {
            providers::insert(&conn, &row)
        }
    }

    /// Deletes an installed model's file and record. The active model can't be deleted.
    pub fn delete(&self, artifact_id: &str) -> Result<(), SayAIError> {
        if self.active_artifact()?.as_deref() == Some(artifact_id) {
            return Err(SayAIError::new(
                ErrorCode::SettingsInvalid,
                "choose another model before deleting the one in use",
            ));
        }
        let conn = lock(&self.db);
        let Some(row) = models::get(&conn, artifact_id)? else {
            return Ok(());
        };
        let file = PathBuf::from(&row.file_path);
        // Defence in depth: only delete a catalogue-style file in a `whisper` folder we
        // created. Installs keep their path when the model folder changes (MOD-04), so
        // this does not require the *current* root.
        let ours = file
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(sayai_core::catalogue::is_valid_file_name)
            && file
                .parent()
                .and_then(|p| p.file_name())
                .is_some_and(|n| n == "whisper");
        if ours {
            match std::fs::remove_file(&file) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => {
                    return Err(SayAIError::new(
                        ErrorCode::InvalidPath,
                        format!("could not delete the model file: {e}"),
                    ))
                }
            }
        }
        models::delete(&conn, artifact_id)?;
        Ok(())
    }

    /// Registers catalogue model files already in `<root>/whisper/` that aren't in the
    /// database (downloaded by an earlier install, a script, or copied by the user).
    /// Each file must match the catalogue size AND SHA-256 — unverified files are never
    /// used. Returns the adopted artifact ids. Slow for large models: run off the UI thread.
    pub fn adopt_existing(
        &self,
        catalogue: &Catalogue,
        root: &Path,
    ) -> Result<Vec<String>, SayAIError> {
        let dir = root.join("whisper");
        let mut adopted = Vec::new();
        for a in &catalogue.artifacts {
            let (Some(sha), true) = (&a.sha256, a.size_bytes > 0) else {
                continue;
            };
            if models::get(&lock(&self.db), &a.id)?.is_some() {
                continue;
            }
            let Ok(file) = sayai_core::paths::safe_join(&dir, &a.file_name) else {
                continue;
            };
            if !std::fs::metadata(&file).is_ok_and(|m| m.is_file() && m.len() == a.size_bytes) {
                continue;
            }
            if sha256_file(&file).as_deref() != Some(sha.as_str()) {
                continue; // damaged or a different file with the same name: leave it alone
            }
            models::insert(
                &lock(&self.db),
                &models::InstalledModelRow {
                    artifact_id: a.id.clone(),
                    catalogue_version: catalogue.catalogue_version.clone(),
                    runtime_id: a.runtime_id.clone(),
                    file_path: file.to_string_lossy().into_owned(),
                    size_bytes: a.size_bytes as i64,
                    sha256: sha.clone(),
                    status: "installed".into(),
                    installed_at: String::new(),
                    last_verified_at: None,
                },
            )?;
            adopted.push(a.id.clone());
        }
        Ok(adopted)
    }

    /// If no model is active yet, activates the first installed one (first run after a
    /// download or adoption). Returns the activated id.
    pub fn ensure_active(&self) -> Result<Option<String>, SayAIError> {
        if self.active_artifact()?.is_some() {
            return Ok(None);
        }
        let first = models::list(&lock(&self.db))?
            .into_iter()
            .find(|m| m.status == "installed")
            .map(|m| m.artifact_id);
        if let Some(id) = &first {
            self.activate(id)?;
        }
        Ok(first)
    }

    /// Startup check: files that vanished or changed size are marked `missing`.
    pub fn reverify(&self) -> Result<usize, SayAIError> {
        let conn = lock(&self.db);
        let mut changed = 0;
        for row in models::list(&conn)? {
            let ok =
                std::fs::metadata(&row.file_path).is_ok_and(|m| m.len() as i64 == row.size_bytes);
            let status = if ok { "installed" } else { "missing" };
            if status != row.status {
                models::set_status(&conn, &row.artifact_id, status)?;
                changed += 1;
            }
        }
        Ok(changed)
    }

    /// Jobs left mid-flight by a crash or quit are marked failed (resume = start again).
    pub fn fail_interrupted_jobs(&self) -> Result<(), SayAIError> {
        let conn = lock(&self.db);
        while let Some(job) = jobs::active_job(&conn)? {
            jobs::set_state(&conn, &job.id, "failed", Some("DOWNLOAD_INTERRUPTED"))?;
        }
        Ok(())
    }
}

/// Lowercase hex SHA-256 of a file, streamed (models are up to ~1.6 GB).
fn sha256_file(path: &Path) -> Option<String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut f = std::fs::File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0_u8; 1 << 20];
    loop {
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Some(
        hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
    )
}

/// Finds an artifact in the catalogue.
pub fn find<'a>(catalogue: &'a Catalogue, artifact_id: &str) -> Result<&'a Artifact, SayAIError> {
    catalogue
        .artifacts
        .iter()
        .find(|a| a.id == artifact_id)
        .ok_or_else(|| SayAIError::new(ErrorCode::ModelNotInstalled, "unknown model"))
}

pub mod custom;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod custom_tests;
