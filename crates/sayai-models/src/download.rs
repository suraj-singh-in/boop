//! Model downloader (ARCHITECTURE §8, SECURITY_PRIVACY §7).
//!
//! `<root>/.partial/<id>.partial` is streamed and hashed; only a file whose SHA-256
//! and size match the catalogue is renamed into `<root>/whisper/<file_name>`.
//! Interrupted downloads resume with a Range request when the server's ETag still
//! matches the one saved next to the partial file; otherwise they restart. A resumed
//! download is still hashed from its first byte.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use reqwest::header::{ACCEPT_RANGES, ETAG, IF_RANGE, RANGE};
use reqwest::{Client, StatusCode};
use sayai_core::catalogue::is_valid_file_name;
use sayai_core::domain::ProcessingLocation;
use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::paths::safe_join;
use sayai_core::policy::classify_endpoint;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::fs;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio_util::sync::CancellationToken;

/// Progress events at most this often (plus one at the end).
pub const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);
const PARTIAL_DIR: &str = ".partial";
const MODELS_DIR: &str = "whisper";

/// What to fetch. Built from a validated catalogue artifact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadRequest {
    pub artifact_id: String,
    pub url: String,
    pub file_name: String,
    pub size_bytes: u64,
    /// Lowercase hex SHA-256 from the catalogue.
    pub sha256: String,
    /// Absolute model root.
    pub root: PathBuf,
    /// Folder inside `<root>/whisper/` for one file of a multi-file model.
    pub subdir: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Progress {
    pub bytes_downloaded: u64,
    pub total_bytes: u64,
    pub bytes_per_second: Option<f64>,
    pub eta_seconds: Option<f64>,
}

/// Saved next to the partial file so a resume only continues the same remote file.
#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
struct PartialMeta {
    url: String,
    etag: String,
}

fn err(code: ErrorCode, msg: impl Into<String>) -> SayAIError {
    SayAIError::new(code, msg)
}

/// HTTPS client for model downloads: rustls, limited redirects that may never leave
/// HTTPS (except to loopback, for tests), generous read timeout for slow links.
pub fn download_client() -> Result<Client, SayAIError> {
    let policy = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= 10 {
            attempt.error("too many redirects")
        } else if url_allowed(attempt.url().as_str()) {
            attempt.follow()
        } else {
            attempt.error("redirect to a non-HTTPS address")
        }
    });
    Client::builder()
        .user_agent(concat!("SayAI/", env!("CARGO_PKG_VERSION")))
        .redirect(policy)
        .connect_timeout(Duration::from_secs(30))
        .read_timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| err(ErrorCode::Internal, format!("HTTP client: {e}")))
}

/// HTTPS anywhere; plain HTTP only for a loopback server (local tests).
fn url_allowed(url: &str) -> bool {
    url.starts_with("https://")
        || (url.starts_with("http://") && classify_endpoint(url) == ProcessingLocation::Local)
}

fn is_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Paths for a request, all validated to stay inside the root.
struct Paths {
    partial: PathBuf,
    meta: PathBuf,
    final_dir: PathBuf,
    final_file: PathBuf,
}

fn paths(req: &DownloadRequest) -> Result<Paths, SayAIError> {
    if !is_valid_file_name(&req.artifact_id) {
        return Err(err(ErrorCode::InvalidPath, "invalid artifact id"));
    }
    let partial_dir = safe_join(&req.root, PARTIAL_DIR)?;
    let mut final_dir = safe_join(&req.root, MODELS_DIR)?;
    if let Some(sub) = &req.subdir {
        if !is_valid_file_name(sub) {
            return Err(err(ErrorCode::InvalidPath, "invalid model folder"));
        }
        final_dir = safe_join(&final_dir, sub)?;
    }
    Ok(Paths {
        partial: safe_join(&partial_dir, &format!("{}.partial", req.artifact_id))?,
        meta: safe_join(&partial_dir, &format!("{}.json", req.artifact_id))?,
        final_file: safe_join(&final_dir, &req.file_name)?,
        final_dir,
    })
}

async fn remove_quietly(path: &Path) {
    // Missing is fine; anything else leaves a stray file the next run overwrites.
    let _ = fs::remove_file(path).await;
}

async fn discard_partial(p: &Paths) {
    remove_quietly(&p.partial).await;
    remove_quietly(&p.meta).await;
}

/// How much of a previous attempt can be reused, and its ETag.
async fn resume_point(p: &Paths, url: &str) -> Option<(u64, String)> {
    let len = fs::metadata(&p.partial).await.ok()?.len();
    let meta: PartialMeta = serde_json::from_slice(&fs::read(&p.meta).await.ok()?).ok()?;
    (len > 0 && meta.url == url).then_some((len, meta.etag))
}

/// Feeds the already-downloaded bytes into the hasher (full re-verification).
async fn hash_existing(path: &Path, hasher: &mut Sha256) -> Result<(), SayAIError> {
    let mut f = fs::File::open(path)
        .await
        .map_err(|e| err(ErrorCode::ModelDownloadFailed, e.to_string()))?;
    let mut buf = vec![0_u8; 1 << 20];
    loop {
        let n = f
            .read(&mut buf)
            .await
            .map_err(|e| err(ErrorCode::ModelDownloadFailed, e.to_string()))?;
        if n == 0 {
            return Ok(());
        }
        hasher.update(&buf[..n]);
    }
}

fn http_error(status: StatusCode) -> SayAIError {
    let e = err(
        ErrorCode::ModelDownloadFailed,
        format!("the download server answered {status}"),
    )
    .with_detail("status", status.as_u16());
    if status.is_server_error() || status == StatusCode::TOO_MANY_REQUESTS {
        e.retryable()
    } else {
        e
    }
}

fn interrupted(e: impl std::fmt::Display) -> SayAIError {
    err(
        ErrorCode::DownloadInterrupted,
        format!("the download was interrupted: {e}"),
    )
    .retryable()
}

/// Downloads, verifies and installs one model file. Returns the installed path.
///
/// On cancel or checksum mismatch the partial file is deleted; on a network
/// interruption it is kept so the next attempt can resume.
pub async fn download(
    client: &Client,
    req: &DownloadRequest,
    cancel: &CancellationToken,
    mut on_progress: impl FnMut(Progress),
) -> Result<PathBuf, SayAIError> {
    if !url_allowed(&req.url) {
        return Err(err(
            ErrorCode::ModelDownloadFailed,
            "model URLs must use HTTPS",
        ));
    }
    // SECURITY §7: artifacts without a hash cannot be downloaded.
    if !is_sha256_hex(&req.sha256) || req.size_bytes == 0 {
        return Err(err(
            ErrorCode::ModelDownloadFailed,
            "this model has no verified checksum yet",
        ));
    }
    let p = paths(req)?;
    if let Some(dir) = p.partial.parent() {
        fs::create_dir_all(dir)
            .await
            .map_err(|e| err(ErrorCode::ModelRootNotWritable, e.to_string()))?;
    }

    let mut hasher = Sha256::new();
    let mut offset = 0_u64;
    let mut request = client.get(&req.url);
    let resume = resume_point(&p, &req.url).await;
    if let Some((len, etag)) = &resume {
        request = request
            .header(RANGE, format!("bytes={len}-"))
            .header(IF_RANGE, etag.as_str());
    }

    let response = tokio::select! {
        () = cancel.cancelled() => return cancelled(&p).await,
        r = request.send() => r.map_err(interrupted)?,
    };
    let status = response.status();
    let resuming = match (&resume, status) {
        (Some((len, _)), StatusCode::PARTIAL_CONTENT) => {
            hash_existing(&p.partial, &mut hasher).await?;
            offset = *len;
            true
        }
        // Server ignored the range (ETag changed, or no range support): start over.
        (_, StatusCode::OK) => false,
        (Some(_), StatusCode::RANGE_NOT_SATISFIABLE) => {
            discard_partial(&p).await;
            return Err(interrupted("the server could not resume; try again"));
        }
        (_, s) => return Err(http_error(s)),
    };

    // Remember the ETag (only if the server supports ranges) for a later resume.
    let etag = response
        .headers()
        .get(ETAG)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let ranges_ok = response
        .headers()
        .get(ACCEPT_RANGES)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.eq_ignore_ascii_case("bytes"))
        || resuming;
    match etag.filter(|_| ranges_ok) {
        Some(etag) => {
            let meta = PartialMeta {
                url: req.url.clone(),
                etag,
            };
            if let Ok(bytes) = serde_json::to_vec(&meta) {
                let _ = fs::write(&p.meta, bytes).await;
            }
        }
        None => remove_quietly(&p.meta).await,
    }

    let mut file = if resuming {
        fs::OpenOptions::new().append(true).open(&p.partial).await
    } else {
        fs::File::create(&p.partial).await
    }
    .map_err(|e| err(ErrorCode::ModelRootNotWritable, e.to_string()))?;

    let started = Instant::now();
    let mut last_emit: Option<Instant> = None;
    let mut received = offset;
    let mut stream = response.bytes_stream();
    loop {
        let chunk = tokio::select! {
            () = cancel.cancelled() => {
                drop(file);
                return cancelled(&p).await;
            }
            c = stream.next() => c,
        };
        let Some(chunk) = chunk else { break };
        let chunk = chunk.map_err(interrupted)?;
        received += chunk.len() as u64;
        if received > req.size_bytes {
            drop(file);
            discard_partial(&p).await;
            return Err(err(
                ErrorCode::ModelChecksumMismatch,
                "the server sent more data than this model's size",
            ));
        }
        hasher.update(&chunk);
        file.write_all(&chunk)
            .await
            .map_err(|e| err(ErrorCode::InsufficientDiskSpace, e.to_string()))?;

        if last_emit.is_none_or(|t| t.elapsed() >= PROGRESS_INTERVAL) {
            last_emit = Some(Instant::now());
            on_progress(progress(received, offset, req.size_bytes, started));
        }
    }
    file.flush()
        .await
        .map_err(|e| err(ErrorCode::ModelDownloadFailed, e.to_string()))?;
    file.sync_all()
        .await
        .map_err(|e| err(ErrorCode::ModelDownloadFailed, e.to_string()))?;
    drop(file);
    on_progress(progress(received, offset, req.size_bytes, started));

    if received != req.size_bytes {
        // Short read without a transport error: keep it, the next try resumes.
        return Err(interrupted(format!(
            "got {received} of {} bytes",
            req.size_bytes
        )));
    }
    let digest = hasher.finalize();
    let actual: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    if actual != req.sha256 {
        discard_partial(&p).await;
        return Err(err(
            ErrorCode::ModelChecksumMismatch,
            "the downloaded file is damaged or not the expected model; it was deleted",
        ));
    }

    fs::create_dir_all(&p.final_dir)
        .await
        .map_err(|e| err(ErrorCode::ModelRootNotWritable, e.to_string()))?;
    // Windows rename does not replace an existing file.
    remove_quietly(&p.final_file).await;
    fs::rename(&p.partial, &p.final_file).await.map_err(|e| {
        err(
            ErrorCode::ModelDownloadFailed,
            format!("install failed: {e}"),
        )
    })?;
    remove_quietly(&p.meta).await;
    Ok(p.final_file)
}

async fn cancelled(p: &Paths) -> Result<PathBuf, SayAIError> {
    discard_partial(p).await;
    Err(err(ErrorCode::DownloadCancelled, "download cancelled"))
}

fn progress(received: u64, offset: u64, total: u64, started: Instant) -> Progress {
    let secs = started.elapsed().as_secs_f64();
    let fresh = received.saturating_sub(offset);
    let bps = (secs >= 0.5 && fresh > 0).then(|| fresh as f64 / secs);
    Progress {
        bytes_downloaded: received,
        total_bytes: total,
        bytes_per_second: bps,
        eta_seconds: bps.map(|b| total.saturating_sub(received) as f64 / b),
    }
}

#[cfg(test)]
mod tests;
