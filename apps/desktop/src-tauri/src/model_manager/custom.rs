//! Custom models (T-107): Whisper GGML files the user dropped into `<root>/whisper/`
//! that the catalogue does not list. They are recorded as `custom:<file name>` with no
//! checksum, so the UI shows them as unverified. Everything else (activate, benchmark,
//! delete) then works through the normal install rows.

use std::io::Read;
use std::path::Path;

use sayai_core::catalogue::{is_valid_file_name, Catalogue};
use sayai_core::error::SayAIError;
use sayai_store::repo::models;

use super::{lock, ModelManager};

pub const CUSTOM_PREFIX: &str = "custom:";

/// whisper.cpp writes the magic as a little-endian u32, so the bytes read `lmgg`.
const MAGICS: [&[u8; 4]; 2] = [b"lmgg", b"ggml"];

pub fn is_custom_id(artifact_id: &str) -> bool {
    artifact_id.starts_with(CUSTOM_PREFIX)
}

fn has_ggml_magic(path: &Path) -> bool {
    let mut head = [0_u8; 4];
    std::fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut head))
        .is_ok()
        && MAGICS.contains(&&head)
}

impl ModelManager {
    /// Registers GGML files in `<root>/whisper/` that are not catalogue models, and
    /// forgets custom entries whose file is gone (unless in use, so the UI can say why
    /// it fails). Returns the custom artifact ids now present.
    pub fn adopt_custom(
        &self,
        catalogue: &Catalogue,
        root: &Path,
    ) -> Result<Vec<String>, SayAIError> {
        let dir = root.join("whisper");
        let mut present = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let Some(name) = entry.file_name().to_str().map(str::to_string) else {
                    continue;
                };
                let path = entry.path();
                let is_bin = name.len() > ".bin".len() && name.to_lowercase().ends_with(".bin");
                let size = match std::fs::metadata(&path) {
                    Ok(m) if m.is_file() => m.len(),
                    _ => continue,
                };
                if !is_bin
                    || !is_valid_file_name(&name)
                    || catalogue.artifacts.iter().any(|a| a.file_name == name)
                    || !has_ggml_magic(&path)
                {
                    continue;
                }
                let id = format!("{CUSTOM_PREFIX}{name}");
                let known = models::get(&lock(&self.db), &id)?;
                if known.as_ref().is_none_or(|k| k.size_bytes != size as i64) {
                    models::insert(
                        &lock(&self.db),
                        &models::InstalledModelRow {
                            artifact_id: id.clone(),
                            catalogue_version: "custom".into(),
                            runtime_id: "whisper.cpp".into(),
                            file_path: path.to_string_lossy().into_owned(),
                            size_bytes: size as i64,
                            sha256: String::new(),
                            status: "installed".into(),
                            installed_at: String::new(),
                            last_verified_at: None,
                        },
                    )?;
                }
                present.push(id);
            }
        }
        let active = self.active_artifact()?;
        let stale: Vec<String> = models::list(&lock(&self.db))?
            .into_iter()
            .map(|r| r.artifact_id)
            .filter(|id| is_custom_id(id) && !present.contains(id))
            .filter(|id| active.as_deref() != Some(id.as_str()))
            .collect();
        for id in stale {
            models::delete(&lock(&self.db), &id)?;
        }
        Ok(present)
    }
}

/// "custom:ggml-medium-q5_0.bin" → "Custom: medium-q5_0".
pub fn custom_display_name(artifact_id: &str) -> String {
    let file = artifact_id
        .strip_prefix(CUSTOM_PREFIX)
        .unwrap_or(artifact_id);
    let stem = file.strip_suffix(".bin").unwrap_or(file);
    format!("Custom: {}", stem.strip_prefix("ggml-").unwrap_or(stem))
}
