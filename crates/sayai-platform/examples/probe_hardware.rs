//! Prints this computer's hardware profile as JSON (read-only).
//!
//!     cargo run -p sayai-platform --example probe_hardware [-- <model folder>]

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::args()
        .nth(1)
        .unwrap_or_else(|| std::env::temp_dir().to_string_lossy().into_owned());
    let profile = sayai_platform::hardware::probe(&root, &[]);
    println!("{}", serde_json::to_string_pretty(&profile)?);
    println!(
        "suggested model folder: {}",
        sayai_platform::hardware::suggested_model_root()
    );
    Ok(())
}
