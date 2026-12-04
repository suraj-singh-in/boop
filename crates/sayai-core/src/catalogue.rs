use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::error::{ErrorCode, SayAIError};

/// Tier of a model artifact.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Tier {
    Fast,
    Balanced,
    Quality,
}

/// Representation of a single model artifact.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Artifact {
    pub id: String,
    pub model_family: String,
    pub display_name: String,
    pub runtime_id: String,
    pub format: String,
    pub quantization: Option<String>,
    pub file_name: String,
    pub download_url: String,
    pub size_bytes: u64,
    pub sha256: Option<String>,
    pub sha1_upstream: Option<String>,
    pub license: String,
    pub source_name: String,
    pub source_url: String,
    pub languages: Vec<String>,
    pub task: String,
    pub tier: Tier,
    pub quality_prior: f64,
    pub speed_prior: f64,
    pub est_working_memory_bytes: u64,
    pub min_ram_bytes: u64,
    pub gpu_recommended: bool,
    pub supported_platforms: Vec<String>,
    #[serde(default)]
    pub notes: Vec<String>,
}

/// The top‑level catalogue structure.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Catalogue {
    pub schema_version: u32,
    pub catalogue_version: String,
    pub artifacts: Vec<Artifact>,
}

/// What the UI shows about a catalogue model (model choice, download confirmation D3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CatalogueEntry {
    pub id: String,
    pub display_name: String,
    pub tier: Tier,
    #[ts(type = "number")]
    pub size_bytes: u64,
    pub languages: Vec<String>,
    pub license: String,
    pub source_name: String,
    pub source_url: String,
    /// Host the file is downloaded from, e.g. `huggingface.co`.
    pub download_host: String,
    /// True when the file is checked against a pinned SHA-256 after download.
    pub has_checksum: bool,
    pub notes: Vec<String>,
}

/// Host part of an http(s) URL, without scheme, port, credentials or path.
fn url_host(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority.rsplit('@').next().unwrap_or("");
    host.split(':').next().unwrap_or("").to_ascii_lowercase()
}

impl From<&Artifact> for CatalogueEntry {
    fn from(a: &Artifact) -> Self {
        Self {
            id: a.id.clone(),
            display_name: a.display_name.clone(),
            tier: a.tier,
            size_bytes: a.size_bytes,
            languages: a.languages.clone(),
            license: a.license.clone(),
            source_name: a.source_name.clone(),
            source_url: a.source_url.clone(),
            download_host: url_host(&a.download_url),
            has_checksum: a.sha256.is_some(),
            notes: a.notes.clone(),
        }
    }
}

/// UI view of every catalogue model, in catalogue order.
pub fn catalogue_entries(catalogue: &Catalogue) -> Vec<CatalogueEntry> {
    catalogue
        .artifacts
        .iter()
        .map(CatalogueEntry::from)
        .collect()
}

/// Checks whether a file name is valid according to the rules:
/// * 1..=128 characters
/// * only ASCII letters, digits, '.', '_' or '-'
/// * not "." or ".."
pub fn is_valid_file_name(name: &str) -> bool {
    if name.is_empty() || name.len() > 128 {
        return false;
    }
    if name == "." || name == ".." {
        return false;
    }
    for ch in name.chars() {
        if !(ch.is_ascii_alphabetic() || ch.is_ascii_digit() || ch == '.' || ch == '_' || ch == '-')
        {
            return false;
        }
    }
    true
}

/// Parses and validates a catalogue JSON string.
///
/// Rules are checked in a fixed order (JSON, schema version, then per artifact);
/// On the first failure a `SayAIError::new(ErrorCode::CatalogueInvalid, message)`
/// is returned.
pub fn parse_catalogue(json: &str) -> Result<Catalogue, SayAIError> {
    // 1. Parse JSON
    let catalogue: Catalogue = serde_json::from_str(json).map_err(|e| {
        SayAIError::new(
            ErrorCode::CatalogueInvalid,
            format!("catalogue JSON is invalid: {}", e),
        )
    })?;

    // 2. Check schema_version
    if catalogue.schema_version != 1 {
        return Err(SayAIError::new(
            ErrorCode::CatalogueInvalid,
            format!("unsupported schema_version: {}", catalogue.schema_version),
        ));
    }

    // 3. Validate each artifact
    let mut seen_ids = HashSet::new();
    for artifact in &catalogue.artifacts {
        // a. duplicate id
        if !seen_ids.insert(&artifact.id) {
            return Err(SayAIError::new(
                ErrorCode::CatalogueInvalid,
                format!("duplicate artifact id: {}", artifact.id),
            ));
        }

        // b. file_name
        if !is_valid_file_name(&artifact.file_name) {
            return Err(SayAIError::new(
                ErrorCode::CatalogueInvalid,
                format!("invalid file_name for {}", artifact.id),
            ));
        }

        // c. URLs must start with https://
        if !artifact.download_url.starts_with("https://")
            || !artifact.source_url.starts_with("https://")
        {
            return Err(SayAIError::new(
                ErrorCode::CatalogueInvalid,
                format!("non-https URL for {}", artifact.id),
            ));
        }

        // d. size_bytes must be set when sha256 is set
        if artifact.sha256.is_some() && artifact.size_bytes == 0 {
            return Err(SayAIError::new(
                ErrorCode::CatalogueInvalid,
                format!(
                    "size_bytes must be set when sha256 is set for {}",
                    artifact.id
                ),
            ));
        }

        // e. sha256 format
        if let Some(ref h) = artifact.sha256 {
            if h.len() != 64 || !h.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')) {
                return Err(SayAIError::new(
                    ErrorCode::CatalogueInvalid,
                    format!("invalid sha256 for {}", artifact.id),
                ));
            }
        }

        // f. priors
        if !(0.0..=1.0).contains(&artifact.quality_prior)
            || !(0.0..=1.0).contains(&artifact.speed_prior)
        {
            return Err(SayAIError::new(
                ErrorCode::CatalogueInvalid,
                format!("prior out of range for {}", artifact.id),
            ));
        }
    }

    Ok(catalogue)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    /// Helper that returns a minimal valid artifact JSON.
    fn artifact_json(id: &str) -> Value {
        json!({
            "id": id,
            "model_family": "whisper",
            "display_name": "Whisper Tiny EN",
            "runtime_id": "whisper-tiny-en",
            "format": "ggml",
            "quantization": null,
            "file_name": "ggml-tiny.en.bin",
            "download_url": "https://example.com/a.bin",
            "size_bytes": 0,
            "sha256": null,
            "sha1_upstream": null,
            "license": "MIT",
            "source_name": "source",
            "source_url": "https://example.com/source",
            "languages": ["en"],
            "task": "transcribe",
            "tier": "fast",
            "quality_prior": 0.5,
            "speed_prior": 0.5,
            "est_working_memory_bytes": 0,
            "min_ram_bytes": 0,
            "gpu_recommended": false,
            "supported_platforms": ["linux"],
            "notes": []
        })
    }

    /// Builds a catalogue JSON string from a list of artifact JSON values.
    fn catalogue_json(artifacts: Vec<Value>) -> String {
        let mut obj = json!({
            "schema_version": 1,
            "catalogue_version": "t",
            "artifacts": artifacts
        });
        // Add an unknown field to test that it is ignored
        obj["_comment"] = json!("x");
        obj.to_string()
    }

    #[test]
    fn parses_valid_catalogue() {
        let a1 = artifact_json("a1");
        let a2 = artifact_json("a2");
        let json = catalogue_json(vec![a1, a2]);

        let res = parse_catalogue(&json).expect("should parse");
        assert_eq!(res.artifacts.len(), 2);
        assert_eq!(res.artifacts[0].tier, Tier::Fast);
    }

    #[test]
    fn ignores_unknown_fields() {
        let a1 = artifact_json("a1");
        let json = catalogue_json(vec![a1]);

        let res = parse_catalogue(&json).expect("should parse");
        assert_eq!(res.artifacts.len(), 1);
    }

    #[test]
    fn rejects_invalid_json() {
        let err = parse_catalogue("{").unwrap_err();
        assert_eq!(err.code, ErrorCode::CatalogueInvalid);
    }

    #[test]
    fn rejects_wrong_schema_version() {
        let obj = json!({
            "schema_version": 2,
            "catalogue_version": "t",
            "artifacts": []
        });
        let json = obj.to_string();
        let err = parse_catalogue(&json).unwrap_err();
        assert_eq!(err.code, ErrorCode::CatalogueInvalid);
    }

    #[test]
    fn rejects_duplicate_ids() {
        let a1 = artifact_json("dup");
        let a2 = artifact_json("dup");
        let json = catalogue_json(vec![a1, a2]);

        let err = parse_catalogue(&json).unwrap_err();
        assert!(err.message.contains("duplicate"));
    }

    #[test]
    fn rejects_bad_file_names() {
        let long_name = "a".repeat(129);
        let bad_names = vec![
            "../x.bin",
            "a/b.bin",
            "a\\b.bin",
            "",
            "..",
            "con fig.bin",
            long_name.as_str(),
        ];
        for name in bad_names {
            let mut a = artifact_json("bad");
            a["file_name"] = json!(name);
            let json = catalogue_json(vec![a]);

            let err = parse_catalogue(&json).unwrap_err();
            assert!(err.message.contains("invalid file_name"));
        }
    }

    #[test]
    fn accepts_good_file_names() {
        assert!(is_valid_file_name("ggml-large-v3-turbo-q5_0.bin"));
    }

    #[test]
    fn rejects_http_download_url() {
        let mut a = artifact_json("http");
        a["download_url"] = json!("http://example.com/a.bin");
        let json = catalogue_json(vec![a]);

        let err = parse_catalogue(&json).unwrap_err();
        assert!(err.message.contains("https"));
    }

    #[test]
    fn rejects_http_source_url() {
        let mut a = artifact_json("http");
        a["source_url"] = json!("http://example.com/source");
        let json = catalogue_json(vec![a]);

        let err = parse_catalogue(&json).unwrap_err();
        assert!(err.message.contains("https"));
    }

    #[test]
    fn rejects_hash_without_size() {
        let mut a = artifact_json("hash");
        a["sha256"] = json!("a".repeat(64));
        a["size_bytes"] = json!(0);
        let json = catalogue_json(vec![a]);

        let err = parse_catalogue(&json).unwrap_err();
        assert!(err.message.contains("size_bytes"));
    }

    #[test]
    fn accepts_hash_with_size() {
        let mut a = artifact_json("hash");
        a["sha256"] = json!("a".repeat(64));
        a["size_bytes"] = json!(100);
        let json = catalogue_json(vec![a]);

        parse_catalogue(&json).expect("should parse");
    }

    #[test]
    fn accepts_real_hash_with_digits() {
        let mut a = artifact_json("real");
        a["sha256"] = json!("9ecf779972d90ba49c06d968637d720dd632c55bbf19d441fb42bf17a411e794");
        a["size_bytes"] = json!(1_624_555_275u64);
        parse_catalogue(&catalogue_json(vec![a])).expect("digits are valid hex");
    }

    #[test]
    fn rejects_uppercase_hash() {
        let mut a = artifact_json("upper");
        a["sha256"] = json!("9ECF779972D90BA49C06D968637D720DD632C55BBF19D441FB42BF17A411E794");
        a["size_bytes"] = json!(100);
        assert!(parse_catalogue(&catalogue_json(vec![a])).is_err());
    }

    #[test]
    fn rejects_malformed_hash() {
        let mut a = artifact_json("hash");
        a["sha256"] = json!("ABC");
        a["size_bytes"] = json!(100);
        let json = catalogue_json(vec![a]);

        let err = parse_catalogue(&json).unwrap_err();
        assert!(err.message.contains("invalid sha256"));
    }

    #[test]
    fn rejects_prior_out_of_range() {
        let mut a = artifact_json("prior");
        a["quality_prior"] = json!(1.5);
        let json = catalogue_json(vec![a]);

        let err = parse_catalogue(&json).unwrap_err();
        assert!(err.message.contains("prior out of range"));
    }

    #[test]
    fn url_host_strips_scheme_port_credentials_and_path() {
        assert_eq!(
            url_host("https://huggingface.co/ggerganov/whisper.cpp/x.bin"),
            "huggingface.co"
        );
        assert_eq!(
            url_host("https://user:pw@Example.COM:8443/a?b#c"),
            "example.com"
        );
        assert_eq!(url_host("http://host"), "host");
        assert_eq!(url_host(""), "");
    }

    #[test]
    fn catalogue_entry_exposes_host_and_checksum_flag() {
        let mut a = artifact_json("a1");
        a["download_url"] = json!("https://huggingface.co/m/resolve/main/a.bin");
        let json =
            json!({ "schema_version": 1, "catalogue_version": "t", "artifacts": [a] }).to_string();
        let cat = parse_catalogue(&json).unwrap();
        let entries = catalogue_entries(&cat);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].id, "a1");
        assert_eq!(entries[0].download_host, "huggingface.co");
        assert_eq!(entries[0].has_checksum, cat.artifacts[0].sha256.is_some());
        let v = serde_json::to_value(&entries[0]).unwrap();
        assert!(v.get("downloadHost").is_some() && v.get("hasChecksum").is_some());
    }
}
