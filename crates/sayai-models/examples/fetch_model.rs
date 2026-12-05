//! Downloads one catalogue model the same way the app does: catalogue lookup →
//! preflight (folder + free space) → resumable download → SHA-256 verify → install.
//!
//!     cargo run -p sayai-models --example fetch_model -- <artifact-id> [model folder]
//!
//! The folder defaults to SayAI's suggested one (ADR-016). Ctrl+C keeps the partial
//! file so running again resumes.

use std::io::Write;
use std::path::PathBuf;
use std::time::Instant;

use sayai_core::catalogue::parse_catalogue;
use sayai_models::download::{download, download_client, DownloadRequest};
use sayai_models::preflight::preflight_download;
use tokio_util::sync::CancellationToken;

const CATALOGUE: &str = include_str!("../../../model-catalogue/catalogue.v1.json");

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let id = args
        .next()
        .ok_or("usage: fetch_model <artifact-id> [model folder]")?;
    let root = PathBuf::from(
        args.next()
            .unwrap_or_else(sayai_platform::hardware::suggested_model_root),
    );

    let catalogue = parse_catalogue(CATALOGUE)?;
    let artifact = catalogue
        .artifacts
        .iter()
        .find(|a| a.id == id)
        .ok_or(format!("{id} is not in the catalogue"))?;
    let sha256 = artifact
        .sha256
        .clone()
        .ok_or("this model has no checksum")?;

    let free = sayai_platform::hardware::free_space(&root.to_string_lossy())
        .value()
        .copied();
    println!(
        "{} ({:.1} MB) -> {}  [free: {}]",
        artifact.display_name,
        artifact.size_bytes as f64 / 1e6,
        root.display(),
        free.map_or("unknown".into(), |f| format!("{:.1} GB", f as f64 / 1e9))
    );
    preflight_download(&root, artifact.size_bytes, free)?;

    let req = DownloadRequest {
        artifact_id: artifact.id.clone(),
        url: artifact.download_url.clone(),
        file_name: artifact.file_name.clone(),
        size_bytes: artifact.size_bytes,
        sha256,
        root,
        subdir: None,
    };
    let started = Instant::now();
    let path = download(&download_client()?, &req, &CancellationToken::new(), |p| {
        print!(
            "\r{:5.1}%  {:6.1} MB  {}",
            p.bytes_downloaded as f64 * 100.0 / p.total_bytes.max(1) as f64,
            p.bytes_downloaded as f64 / 1e6,
            p.bytes_per_second
                .map_or(String::new(), |b| format!("{:.1} MB/s", b / 1e6))
        );
        let _ = std::io::stdout().flush();
    })
    .await?;
    println!(
        "\nverified (SHA-256 ok) and installed in {:.0} s: {}",
        started.elapsed().as_secs_f64(),
        path.display()
    );
    Ok(())
}
