use std::sync::atomic::{AtomicU64, Ordering};

use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::*;

static NEXT: AtomicU64 = AtomicU64::new(0);

/// A fresh, empty model root under the temp dir; removed on drop.
struct TempRoot(PathBuf);

impl TempRoot {
    fn new() -> Self {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "sayai-dl-test-{}-{n}-{}",
            std::process::id(),
            Instant::now().elapsed().as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn body(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i * 31 % 251) as u8).collect()
}

fn sha_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn request(server: &MockServer, root: &Path, data: &[u8]) -> DownloadRequest {
    DownloadRequest {
        artifact_id: "whisper-test".into(),
        url: format!("{}/ggml-test.bin", server.uri()),
        file_name: "ggml-test.bin".into(),
        size_bytes: data.len() as u64,
        sha256: sha_hex(data),
        root: root.to_path_buf(),
        subdir: None,
    }
}

fn partial_path(root: &Path) -> PathBuf {
    root.join(".partial").join("whisper-test.partial")
}

fn installed(root: &Path) -> PathBuf {
    root.join("whisper").join("ggml-test.bin")
}

async fn run(req: &DownloadRequest) -> (Result<PathBuf, SayAIError>, Vec<Progress>) {
    let client = download_client().unwrap();
    let mut seen = Vec::new();
    let result = download(&client, req, &CancellationToken::new(), |p| seen.push(p)).await;
    (result, seen)
}

#[tokio::test]
async fn downloads_verifies_and_installs() {
    let server = MockServer::start().await;
    let data = body(300_000);
    Mock::given(method("GET"))
        .and(path("/ggml-test.bin"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("ETag", "\"v1\"")
                .insert_header("Accept-Ranges", "bytes")
                .set_body_bytes(data.clone()),
        )
        .mount(&server)
        .await;
    let root = TempRoot::new();
    let req = request(&server, &root.0, &data);
    let (result, progress) = run(&req).await;

    let path = result.unwrap();
    assert_eq!(path, installed(&root.0));
    assert_eq!(std::fs::read(&path).unwrap(), data);
    assert!(!partial_path(&root.0).exists(), "partial removed");
    let last = progress.last().unwrap();
    assert_eq!(
        (last.bytes_downloaded, last.total_bytes),
        (300_000, 300_000)
    );
}

#[tokio::test]
async fn mod_02_resumes_with_matching_etag() {
    let server = MockServer::start().await;
    let data = body(200_000);
    let half = 120_000;
    Mock::given(method("GET"))
        .and(header("Range", "bytes=120000-"))
        .and(header("If-Range", "\"v1\""))
        .respond_with(
            ResponseTemplate::new(206)
                .insert_header("ETag", "\"v1\"")
                .set_body_bytes(data[half..].to_vec()),
        )
        .expect(1)
        .mount(&server)
        .await;
    let root = TempRoot::new();
    let req = request(&server, &root.0, &data);
    std::fs::create_dir_all(root.0.join(".partial")).unwrap();
    std::fs::write(partial_path(&root.0), &data[..half]).unwrap();
    std::fs::write(
        root.0.join(".partial").join("whisper-test.json"),
        serde_json::to_vec(&PartialMeta {
            url: req.url.clone(),
            etag: "\"v1\"".into(),
        })
        .unwrap(),
    )
    .unwrap();

    let (result, progress) = run(&req).await;
    assert_eq!(std::fs::read(result.unwrap()).unwrap(), data);
    assert_eq!(progress.last().unwrap().bytes_downloaded, 200_000);
}

#[tokio::test]
async fn mod_02_restarts_when_server_ignores_the_range() {
    // ETag changed upstream: server answers 200 with the whole (new) file.
    let server = MockServer::start().await;
    let data = body(50_000);
    Mock::given(method("GET"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("ETag", "\"v2\"")
                .set_body_bytes(data.clone()),
        )
        .mount(&server)
        .await;
    let root = TempRoot::new();
    let req = request(&server, &root.0, &data);
    std::fs::create_dir_all(root.0.join(".partial")).unwrap();
    std::fs::write(partial_path(&root.0), b"stale bytes from an older file").unwrap();
    std::fs::write(
        root.0.join(".partial").join("whisper-test.json"),
        br#"{"url":"x","etag":"\"v1\""}"#,
    )
    .unwrap();

    let (result, _) = run(&req).await;
    assert_eq!(std::fs::read(result.unwrap()).unwrap(), data);
}

#[tokio::test]
async fn mod_03_checksum_mismatch_deletes_partial() {
    let server = MockServer::start().await;
    let data = body(10_000);
    let mut tampered = data.clone();
    tampered[5] ^= 0xFF;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(tampered))
        .mount(&server)
        .await;
    let root = TempRoot::new();
    let req = request(&server, &root.0, &data);
    let (result, _) = run(&req).await;
    assert_eq!(result.unwrap_err().code, ErrorCode::ModelChecksumMismatch);
    assert!(!partial_path(&root.0).exists());
    assert!(!installed(&root.0).exists(), "never installed");
}

#[tokio::test]
async fn not_found_is_a_permanent_failure() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(404))
        .mount(&server)
        .await;
    let root = TempRoot::new();
    let req = request(&server, &root.0, &body(10));
    let e = run(&req).await.0.unwrap_err();
    assert_eq!(e.code, ErrorCode::ModelDownloadFailed);
    assert!(!e.retryable);
}

#[tokio::test]
async fn server_error_is_retryable() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(503))
        .mount(&server)
        .await;
    let root = TempRoot::new();
    let e = run(&request(&server, &root.0, &body(10)))
        .await
        .0
        .unwrap_err();
    assert!(e.retryable);
}

#[tokio::test]
async fn cancel_on_a_slow_server_cleans_up() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_bytes(body(1000))
                .set_delay(Duration::from_secs(10)),
        )
        .mount(&server)
        .await;
    let root = TempRoot::new();
    let req = request(&server, &root.0, &body(1000));
    let token = CancellationToken::new();
    let canceller = token.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(200)).await;
        canceller.cancel();
    });
    let started = Instant::now();
    let client = download_client().unwrap();
    let e = download(&client, &req, &token, |_| {}).await.unwrap_err();
    assert_eq!(e.code, ErrorCode::DownloadCancelled);
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "cancel is prompt"
    );
    assert!(!partial_path(&root.0).exists());
}

#[tokio::test]
async fn oversized_body_is_rejected() {
    let server = MockServer::start().await;
    let data = body(1000);
    let mut bigger = data.clone();
    bigger.extend_from_slice(&[0; 500]);
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(bigger))
        .mount(&server)
        .await;
    let root = TempRoot::new();
    let e = run(&request(&server, &root.0, &data)).await.0.unwrap_err();
    assert_eq!(e.code, ErrorCode::ModelChecksumMismatch);
    assert!(!partial_path(&root.0).exists());
}

#[tokio::test]
async fn short_body_is_interrupted_and_kept_for_resume() {
    let server = MockServer::start().await;
    let data = body(1000);
    Mock::given(method("GET"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("ETag", "\"v1\"")
                .insert_header("Accept-Ranges", "bytes")
                .set_body_bytes(data[..600].to_vec()),
        )
        .mount(&server)
        .await;
    let root = TempRoot::new();
    let e = run(&request(&server, &root.0, &data)).await.0.unwrap_err();
    assert_eq!(e.code, ErrorCode::DownloadInterrupted);
    assert!(e.retryable);
    assert_eq!(std::fs::metadata(partial_path(&root.0)).unwrap().len(), 600);
    assert!(root.0.join(".partial").join("whisper-test.json").exists());
}

#[tokio::test]
async fn refuses_unsafe_requests_before_any_network() {
    let root = TempRoot::new();
    let ok = DownloadRequest {
        artifact_id: "whisper-test".into(),
        url: "https://example.invalid/ggml-test.bin".into(),
        file_name: "ggml-test.bin".into(),
        size_bytes: 10,
        sha256: "a".repeat(64),
        root: root.0.clone(),
        subdir: None,
    };
    let client = download_client().unwrap();
    let go = |r: DownloadRequest| {
        let client = client.clone();
        async move { download(&client, &r, &CancellationToken::new(), |_| {}).await }
    };
    let plain_http = DownloadRequest {
        url: "http://example.com/x.bin".into(),
        ..ok.clone()
    };
    assert_eq!(
        go(plain_http).await.unwrap_err().code,
        ErrorCode::ModelDownloadFailed
    );
    let no_hash = DownloadRequest {
        sha256: String::new(),
        ..ok.clone()
    };
    assert_eq!(
        go(no_hash).await.unwrap_err().code,
        ErrorCode::ModelDownloadFailed
    );
    let traversal = DownloadRequest {
        file_name: "..\\evil.bin".into(),
        ..ok.clone()
    };
    assert_eq!(
        go(traversal).await.unwrap_err().code,
        ErrorCode::InvalidPath
    );
    let bad_id = DownloadRequest {
        artifact_id: "../x".into(),
        ..ok
    };
    assert_eq!(go(bad_id).await.unwrap_err().code, ErrorCode::InvalidPath);
}

#[test]
fn url_policy() {
    assert!(url_allowed("https://huggingface.co/x"));
    assert!(url_allowed("http://127.0.0.1:8080/x"));
    assert!(!url_allowed("http://huggingface.co/x"));
    assert!(!url_allowed(r"http://evil.com\@127.0.0.1/x"));
    assert!(!url_allowed("ftp://x"));
}

#[tokio::test]
async fn installs_into_a_validated_subfolder() {
    let server = MockServer::start().await;
    let data = body(5_000);
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(data.clone()))
        .mount(&server)
        .await;
    let root = TempRoot::new();
    let req = DownloadRequest {
        subdir: Some("parakeet".into()),
        ..request(&server, &root.0, &data)
    };
    let path = run(&req).await.0.unwrap();
    assert_eq!(path, root.0.join("whisper/parakeet/ggml-test.bin"));
    assert_eq!(std::fs::read(path).unwrap(), data);

    for bad in ["..", "a/b", "a\\b", ""] {
        let req = DownloadRequest {
            subdir: Some(bad.into()),
            ..request(&server, &root.0, &data)
        };
        assert_eq!(
            run(&req).await.0.unwrap_err().code,
            ErrorCode::InvalidPath,
            "{bad:?}"
        );
    }
}
