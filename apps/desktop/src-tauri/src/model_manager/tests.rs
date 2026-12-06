//! Integration: wiremock server + temp model folder + in-memory database.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use sayai_core::catalogue::Tier;
use sha2::{Digest, Sha256};
use wiremock::matchers::method;
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::*;

static NEXT: AtomicU64 = AtomicU64::new(0);

struct TempRoot(PathBuf);

impl TempRoot {
    fn new() -> Self {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("sayai-mm-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[derive(Default)]
struct Recorder(Mutex<Vec<ModelDownloadProgress>>);

impl DownloadEvents for Recorder {
    fn progress(&self, event: &ModelDownloadProgress) {
        self.0.lock().unwrap().push(event.clone());
    }
}

fn db() -> Arc<Mutex<Connection>> {
    let mut conn = sayai_store::db::open_in_memory().unwrap();
    sayai_store::migrate::migrate(&mut conn, sayai_store::migrate::MIGRATIONS).unwrap();
    Arc::new(Mutex::new(conn))
}

fn artifact(id: &str, url: String, data: &[u8]) -> Artifact {
    let hash: String = Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    Artifact {
        id: id.into(),
        model_family: "whisper".into(),
        display_name: "Test".into(),
        runtime_id: "whisper.cpp".into(),
        format: "ggml".into(),
        quantization: None,
        file_name: format!("ggml-{id}.bin"),
        download_url: url,
        size_bytes: data.len() as u64,
        sha256: Some(hash),
        sha1_upstream: None,
        license: "MIT".into(),
        source_name: "test".into(),
        source_url: "https://example.com".into(),
        languages: vec!["en".into()],
        task: "transcription".into(),
        tier: Tier::Fast,
        quality_prior: 0.5,
        speed_prior: 0.5,
        est_working_memory_bytes: 1,
        min_ram_bytes: 1,
        gpu_recommended: false,
        supported_platforms: vec![],
        notes: vec![],
        extra_files: vec![],
        folder: None,
        no_prompt: false,
    }
}

async fn serve(data: &[u8]) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(data.to_vec()))
        .mount(&server)
        .await;
    server
}

fn manager() -> (ModelManager, Arc<Recorder>) {
    let rec = Arc::new(Recorder::default());
    (ModelManager::new(db(), rec.clone()).unwrap(), rec)
}

async fn install(m: &ModelManager, a: &Artifact, root: &Path) -> Result<PathBuf, SayAIError> {
    let (job, cancel) = m.begin(a, root)?;
    m.run(&job, a, "t", root, Some(u64::MAX / 4), &cancel).await
}

#[tokio::test]
async fn download_installs_and_lists_with_state_sequence() {
    let data = vec![7_u8; 50_000];
    let server = serve(&data).await;
    let root = TempRoot::new();
    let (m, rec) = manager();
    let a = artifact("base", format!("{}/m.bin", server.uri()), &data);

    let path = install(&m, &a, &root.0).await.unwrap();
    assert!(path.ends_with("whisper/ggml-base.bin") || path.ends_with(r"whisper\ggml-base.bin"));

    let states: Vec<_> = rec.0.lock().unwrap().iter().map(|e| e.state).collect();
    assert_eq!(states.first(), Some(&ModelInstallState::CheckingSpace));
    assert_eq!(states.last(), Some(&ModelInstallState::Ready));
    let pos = |s| states.iter().position(|&x| x == s).unwrap();
    assert!(pos(ModelInstallState::Downloading) < pos(ModelInstallState::Installing));

    let list = m.list().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].artifact_id, "base");
    assert_eq!(list[0].status, InstalledModelStatus::Installed);
    assert!(!list[0].is_active);
}

#[tokio::test]
async fn mod_03_mismatch_is_never_registered() {
    let server = serve(b"not the model").await;
    let root = TempRoot::new();
    let (m, rec) = manager();
    let a = artifact("base", format!("{}/m.bin", server.uri()), b"the real model");
    let e = install(&m, &a, &root.0).await.unwrap_err();
    assert_ne!(e.code, ErrorCode::Internal);
    assert!(m.list().unwrap().is_empty(), "never registered early");
    let last = rec.0.lock().unwrap().last().cloned().unwrap();
    assert_eq!(last.state, ModelInstallState::Failed);
    assert!(last.error.is_some());
}

#[tokio::test]
async fn one_download_at_a_time_and_cancel() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_bytes(vec![1_u8; 1000])
                .set_delay(std::time::Duration::from_secs(10)),
        )
        .mount(&server)
        .await;
    let root = TempRoot::new();
    let (m, rec) = manager();
    let a = artifact("small", format!("{}/m.bin", server.uri()), &[1_u8; 1000]);
    let (job, cancel) = m.begin(&a, &root.0).unwrap();
    assert!(m.begin(&a, &root.0).is_err(), "second download refused");

    let started = Instant::now();
    let m = Arc::new(m);
    let runner = {
        let (m, a, root, job) = (m.clone(), a.clone(), root.0.clone(), job.clone());
        tokio::spawn(async move { m.run(&job, &a, "t", &root, None, &cancel).await })
    };
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    m.cancel(Some(&job));
    let e = runner.await.unwrap().unwrap_err();
    assert_eq!(e.code, ErrorCode::DownloadCancelled);
    assert!(started.elapsed().as_secs() < 5);
    assert_eq!(
        rec.0.lock().unwrap().last().unwrap().state,
        ModelInstallState::Cancelled
    );
    assert!(m.begin(&a, &root.0).is_ok(), "slot freed after cancel");
}

#[tokio::test]
async fn activate_and_delete_rules() {
    let data = vec![3_u8; 4000];
    let server = serve(&data).await;
    let root = TempRoot::new();
    let (m, _) = manager();
    let a = artifact("tiny", format!("{}/a.bin", server.uri()), &data);
    let b = artifact("base", format!("{}/b.bin", server.uri()), &data);
    let pa = install(&m, &a, &root.0).await.unwrap();
    let pb = install(&m, &b, &root.0).await.unwrap();

    assert_eq!(
        m.activate("nope").unwrap_err().code,
        ErrorCode::ModelNotInstalled
    );
    m.activate("tiny").unwrap();
    assert_eq!(m.active_artifact().unwrap().as_deref(), Some("tiny"));
    let active: Vec<_> = m
        .list()
        .unwrap()
        .into_iter()
        .filter(|x| x.is_active)
        .collect();
    assert_eq!(active.len(), 1);

    assert!(m.delete("tiny").is_err(), "active model can't be deleted");
    assert!(pa.exists());
    m.delete("base").unwrap();
    assert!(!pb.exists(), "file removed");
    assert_eq!(m.list().unwrap().len(), 1);

    m.activate("tiny").unwrap(); // re-activating updates, doesn't duplicate
    assert_eq!(m.active_artifact().unwrap().as_deref(), Some("tiny"));
}

#[tokio::test]
async fn reverify_marks_missing_files() {
    let data = vec![9_u8; 2048];
    let server = serve(&data).await;
    let root = TempRoot::new();
    let (m, _) = manager();
    let a = artifact("tiny", format!("{}/a.bin", server.uri()), &data);
    let path = install(&m, &a, &root.0).await.unwrap();
    assert_eq!(m.reverify().unwrap(), 0);
    std::fs::remove_file(&path).unwrap();
    assert_eq!(m.reverify().unwrap(), 1);
    assert_eq!(m.list().unwrap()[0].status, InstalledModelStatus::Missing);
}

#[tokio::test]
async fn unhashed_artifact_is_refused() {
    let (m, _) = manager();
    let mut a = artifact("x", "https://example.com/x.bin".into(), b"x");
    a.sha256 = None;
    assert_eq!(
        m.begin(&a, &std::env::temp_dir()).unwrap_err().code,
        ErrorCode::ModelDownloadFailed
    );
}

#[tokio::test]
async fn interrupted_jobs_are_failed_on_startup() {
    let (m, _) = manager();
    let a = artifact("x", "https://example.com/x.bin".into(), b"x");
    let (job, _) = m.begin(&a, &std::env::temp_dir()).unwrap();
    m.fail_interrupted_jobs().unwrap();
    let row = sayai_store::repo::jobs::get(&m.db.lock().unwrap(), &job)
        .unwrap()
        .unwrap();
    assert_eq!(row.state, "failed");
}

#[tokio::test]
async fn adopts_verified_files_and_activates_one() {
    let root = TempRoot::new();
    let (m, _) = manager();
    let good = artifact(
        "base",
        "https://example.com/b.bin".into(),
        b"real model bytes",
    );
    let bad = artifact(
        "tiny",
        "https://example.com/t.bin".into(),
        b"expected content",
    );
    let dir = root.0.join("whisper");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(&good.file_name), b"real model bytes").unwrap();
    // Same size, different bytes: must not be trusted.
    std::fs::write(dir.join(&bad.file_name), b"tampered content").unwrap();
    let catalogue = Catalogue {
        schema_version: 1,
        catalogue_version: "t".into(),
        artifacts: vec![good, bad],
    };

    assert_eq!(m.adopt_existing(&catalogue, &root.0).unwrap(), ["base"]);
    assert!(
        m.adopt_existing(&catalogue, &root.0).unwrap().is_empty(),
        "idempotent"
    );
    assert_eq!(m.ensure_active().unwrap().as_deref(), Some("base"));
    assert_eq!(m.ensure_active().unwrap(), None, "keeps the user's choice");
    let (id, path) = m.active_model_file().unwrap();
    assert_eq!(id, "base");
    assert!(path.ends_with("ggml-base.bin"));
}

#[tokio::test]
async fn stt_01_and_02_active_model_errors() {
    let root = TempRoot::new();
    let (m, _) = manager();
    assert_eq!(
        m.active_model_file().unwrap_err().code,
        ErrorCode::ModelNotInstalled
    );
    let data = vec![1_u8; 3000];
    let server = serve(&data).await;
    let a = artifact("tiny", format!("{}/m.bin", server.uri()), &data);
    let path = install(&m, &a, &root.0).await.unwrap();
    m.activate("tiny").unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(
        m.active_model_file().unwrap_err().code,
        ErrorCode::ModelFileMissing
    );
}

const MAIN: &[u8] = b"encoder bytes of the model";
const DEC: &[u8] = b"decoder";
const TOK: &[u8] = b"<blk> 0\nhello 1\n";

fn hex(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A folder model: `enc.onnx` (main) + `dec.onnx` + `tokens.txt` in `<root>/whisper/fm`.
fn folder_artifact(base: &str) -> Artifact {
    let mut a = artifact("fm", format!("{base}/enc"), MAIN);
    a.file_name = "enc.onnx".into();
    a.runtime_id = "sherpa-onnx".into();
    a.folder = Some("fm".into());
    a.extra_files = [("dec.onnx", DEC), ("tokens.txt", TOK)]
        .iter()
        .map(|(n, d)| sayai_core::catalogue::ArtifactFile {
            file_name: (*n).into(),
            download_url: format!("{base}/{n}"),
            size_bytes: d.len() as u64,
            sha256: hex(d),
        })
        .collect();
    a
}

async fn serve_files(files: &[(&str, &[u8])]) -> MockServer {
    use wiremock::matchers::path;
    let server = MockServer::start().await;
    for (p, d) in files {
        Mock::given(method("GET"))
            .and(path(*p))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(d.to_vec()))
            .mount(&server)
            .await;
    }
    server
}

async fn serve_folder() -> MockServer {
    serve_files(&[("/enc", MAIN), ("/dec.onnx", DEC), ("/tokens.txt", TOK)]).await
}

#[tokio::test]
async fn folder_model_downloads_every_file_with_total_progress() {
    let server = serve_folder().await;
    let root = TempRoot::new();
    let (m, rec) = manager();
    let a = folder_artifact(&server.uri());
    let total = (MAIN.len() + DEC.len() + TOK.len()) as u64;

    let path = install(&m, &a, &root.0).await.unwrap();
    assert!(path.ends_with("whisper/fm") || path.ends_with(r"whisper\fm"));
    assert_eq!(std::fs::read(path.join("enc.onnx")).unwrap(), MAIN);
    assert_eq!(std::fs::read(path.join("dec.onnx")).unwrap(), DEC);
    assert_eq!(std::fs::read(path.join("tokens.txt")).unwrap(), TOK);

    let events = rec.0.lock().unwrap();
    assert!(events.iter().all(|e| e.total_bytes == total));
    let last = events.last().unwrap();
    assert_eq!(
        (last.state, last.bytes_downloaded),
        (ModelInstallState::Ready, total)
    );
    drop(events);
    let list = m.list().unwrap();
    assert_eq!(list[0].size_bytes, total);
    assert_eq!(list[0].file_path, path.to_string_lossy());

    m.activate("fm").unwrap();
    assert_eq!(m.active_model_file().unwrap().1, path);
}

#[tokio::test]
async fn folder_model_is_not_installed_when_one_file_fails_verification() {
    let server = serve_folder().await;
    let root = TempRoot::new();
    let (m, _) = manager();
    let mut a = folder_artifact(&server.uri());
    a.extra_files[1].sha256 = hex(b"something else");
    let e = install(&m, &a, &root.0).await.unwrap_err();
    assert_eq!(e.code, ErrorCode::ModelChecksumMismatch);
    assert!(m.list().unwrap().is_empty(), "never registered early");
}

#[tokio::test]
async fn folder_model_delete_removes_the_folder_and_reverify_notices_gaps() {
    let server = serve_folder().await;
    let root = TempRoot::new();
    let (m, _) = manager();
    let a = folder_artifact(&server.uri());
    let path = install(&m, &a, &root.0).await.unwrap();
    assert_eq!(m.reverify().unwrap(), 0);
    std::fs::remove_file(path.join("tokens.txt")).unwrap();
    assert_eq!(m.reverify().unwrap(), 1, "an incomplete folder is missing");
    m.delete("fm").unwrap();
    assert!(!path.exists(), "folder removed");
    assert!(m.list().unwrap().is_empty());
}

#[tokio::test]
async fn folder_model_skips_files_that_already_verify() {
    // The server no longer has the main file: a retry must reuse the one on disk.
    let server = serve_files(&[("/dec.onnx", DEC), ("/tokens.txt", TOK)]).await;
    let root = TempRoot::new();
    let (m, _) = manager();
    let a = folder_artifact(&server.uri());
    let dir = root.0.join("whisper").join("fm");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("enc.onnx"), MAIN).unwrap();
    install(&m, &a, &root.0).await.unwrap();
    assert_eq!(m.list().unwrap().len(), 1);
}

#[test]
fn adopts_a_complete_folder_but_not_a_damaged_one() {
    let root = TempRoot::new();
    let (m, _) = manager();
    let a = folder_artifact("https://example.com");
    let dir = root.0.join("whisper").join("fm");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("enc.onnx"), MAIN).unwrap();
    std::fs::write(dir.join("dec.onnx"), DEC).unwrap();
    std::fs::write(dir.join("tokens.txt"), b"<blk> 0\nhello 2\n").unwrap(); // same size, wrong bytes
    let catalogue = Catalogue {
        schema_version: 1,
        catalogue_version: "t".into(),
        artifacts: vec![a],
    };
    assert!(m.adopt_existing(&catalogue, &root.0).unwrap().is_empty());
    std::fs::write(dir.join("tokens.txt"), TOK).unwrap();
    assert_eq!(m.adopt_existing(&catalogue, &root.0).unwrap(), ["fm"]);
    let row = &m.list().unwrap()[0];
    assert_eq!(row.file_path, dir.to_string_lossy());
}
