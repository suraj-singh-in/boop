//! Custom model discovery (T-107) against a temp model folder.

use std::sync::atomic::{AtomicU64, Ordering};

use sayai_core::catalogue::Tier;

use super::custom::custom_display_name;
use super::*;

static NEXT: AtomicU64 = AtomicU64::new(0);

struct TempRoot(PathBuf);

impl TempRoot {
    fn new() -> Self {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("sayai-custom-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("whisper")).unwrap();
        Self(dir)
    }
    fn put(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let p = self.0.join("whisper").join(name);
        std::fs::write(&p, bytes).unwrap();
        p
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct NoEvents;
impl DownloadEvents for NoEvents {
    fn progress(&self, _: &ModelDownloadProgress) {}
}

fn manager() -> ModelManager {
    let mut conn = sayai_store::db::open_in_memory().unwrap();
    sayai_store::migrate::migrate(&mut conn, sayai_store::migrate::MIGRATIONS).unwrap();
    ModelManager::new(Arc::new(Mutex::new(conn)), Arc::new(NoEvents)).unwrap()
}

fn catalogue_with(file_name: &str) -> Catalogue {
    let artifact = Artifact {
        id: "base".into(),
        model_family: "whisper".into(),
        display_name: "Base".into(),
        runtime_id: "whisper.cpp".into(),
        format: "ggml".into(),
        quantization: None,
        file_name: file_name.into(),
        download_url: "https://example.com/b.bin".into(),
        size_bytes: 10,
        sha256: None,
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
    };
    Catalogue {
        schema_version: 1,
        catalogue_version: "t".into(),
        artifacts: vec![artifact],
    }
}

const MAGIC: &[u8] = b"lmgg\x99\xca\x00\x00rest-of-file";

#[test]
fn lists_custom_files_but_not_catalogue_or_non_ggml() {
    let root = TempRoot::new();
    root.put("ggml-medium-q5_0.bin", MAGIC);
    root.put("ggml-base.bin", MAGIC); // catalogue file: not custom
    root.put("notes.bin", b"hello world, not a model");
    root.put("ggml-fake.txt", MAGIC);
    let m = manager();
    let cat = catalogue_with("ggml-base.bin");
    assert_eq!(
        m.adopt_custom(&cat, &root.0).unwrap(),
        ["custom:ggml-medium-q5_0.bin"]
    );
    let list = m.list().unwrap();
    assert_eq!(list.len(), 1);
    assert!(list[0].is_custom);
    assert_eq!(list[0].size_bytes, MAGIC.len() as u64);
    assert_eq!(list[0].sha256, "");
    assert_eq!(
        custom_display_name(&list[0].artifact_id),
        "Custom: medium-q5_0"
    );
}

#[test]
fn custom_model_can_be_activated_then_deleted() {
    let root = TempRoot::new();
    let file = root.put("ggml-medium-q5_0.bin", MAGIC);
    let m = manager();
    let cat = catalogue_with("ggml-base.bin");
    m.adopt_custom(&cat, &root.0).unwrap();
    let id = "custom:ggml-medium-q5_0.bin";
    m.activate(id).unwrap();
    assert_eq!(m.active_model_file().unwrap().1, file);
    assert!(m.delete(id).is_err(), "active model can't be deleted");
    m.ensure_active().unwrap();
    let other = root.put("ggml-small.bin", MAGIC);
    m.adopt_custom(&cat, &root.0).unwrap();
    m.activate("custom:ggml-small.bin").unwrap();
    m.delete(id).unwrap();
    assert!(!file.exists());
    assert!(other.exists(), "only the chosen file is deleted");
    assert!(m.list().unwrap().iter().all(|r| r.artifact_id != id));
}

#[test]
fn rejects_traversal_in_custom_ids() {
    let root = TempRoot::new();
    let outside = root.0.join("secret.bin");
    std::fs::write(&outside, MAGIC).unwrap();
    let m = manager();
    let cat = catalogue_with("ggml-base.bin");
    m.adopt_custom(&cat, &root.0).unwrap();
    assert!(m.list().unwrap().is_empty());
    assert!(m.activate("custom:../secret.bin").is_err());
    m.delete("custom:../secret.bin").unwrap();
    assert!(outside.exists());
}

#[test]
fn forgets_custom_entries_whose_file_is_gone() {
    let root = TempRoot::new();
    let file = root.put("ggml-tiny-q8.bin", MAGIC);
    let m = manager();
    let cat = catalogue_with("ggml-base.bin");
    m.adopt_custom(&cat, &root.0).unwrap();
    std::fs::remove_file(&file).unwrap();
    assert!(m.adopt_custom(&cat, &root.0).unwrap().is_empty());
    assert!(m.list().unwrap().is_empty());
}
