//! The shipped model catalogue must always pass the parser (T-030).

use std::collections::HashSet;

use sayai_core::catalogue::{parse_catalogue, Tier, SHERPA_RUNTIME};

const SEED: &str = include_str!("../../../model-catalogue/catalogue.v1.json");

const SWIFT: &str = "whisper-hinglish-swift";

#[test]
fn catalogue_seed_parses_with_ten_unique_artifacts() {
    let cat = parse_catalogue(SEED).expect("shipped catalogue must be valid");
    assert_eq!(cat.schema_version, 1);
    assert_eq!(cat.artifacts.len(), 10);
    let ids: HashSet<_> = cat.artifacts.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(ids.len(), 10, "artifact ids must be unique");
    let files: HashSet<_> = cat.artifacts.iter().map(|a| a.file_name.as_str()).collect();
    assert_eq!(files.len(), 10, "file names must be unique");
}

#[test]
fn catalogue_seed_english_only_models_say_so() {
    let cat = parse_catalogue(SEED).expect("valid");
    for a in cat
        .artifacts
        .iter()
        .filter(|a| a.runtime_id != SHERPA_RUNTIME && a.id != SWIFT)
    {
        if a.file_name.contains(".en.") || a.id.ends_with("-en") {
            assert_eq!(a.languages, ["en"], "{} is English-only", a.id);
        } else {
            // The catalogue marks whisper's ~99-language models with one tag.
            assert_eq!(a.languages, ["multilingual"], "{} is multilingual", a.id);
        }
    }
}

#[test]
fn catalogue_seed_covers_every_tier_from_one_source() {
    let cat = parse_catalogue(SEED).expect("valid");
    for tier in [Tier::Fast, Tier::Balanced, Tier::Quality] {
        assert!(cat.artifacts.iter().any(|a| a.tier == tier), "{tier:?}");
    }
    for a in cat
        .artifacts
        .iter()
        .filter(|a| a.runtime_id != SHERPA_RUNTIME && a.id != SWIFT)
    {
        assert!(
            a.download_url
                .starts_with("https://huggingface.co/ggerganov/whisper.cpp/resolve/main/"),
            "{} downloads from the pinned whisper.cpp repo",
            a.id
        );
        assert!(a.download_url.ends_with(&a.file_name), "{}", a.id);
    }
}

#[test]
fn catalogue_seed_parakeet_is_a_complete_verified_folder_model() {
    let cat = parse_catalogue(SEED).expect("valid");
    let p = cat
        .artifacts
        .iter()
        .find(|a| a.runtime_id == SHERPA_RUNTIME)
        .expect("parakeet is in the catalogue");
    assert_eq!(p.folder.as_deref(), Some("parakeet-tdt-0.6b-v3-int8"));
    assert_eq!(p.license, "CC-BY-4.0");
    assert_eq!(p.languages.len(), 25);
    assert!(!p.languages.iter().any(|l| l == "hi"), "no Hindi");
    let mut names: Vec<&str> = std::iter::once(p.file_name.as_str())
        .chain(p.extra_files.iter().map(|f| f.file_name.as_str()))
        .collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "decoder.int8.onnx",
            "encoder.int8.onnx",
            "joiner.int8.onnx",
            "tokens.txt"
        ]
    );
    assert_eq!(
        p.total_size_bytes(),
        652_282_294 + 11_845_274 + 6_355_277 + 93_939
    );
    for f in &p.extra_files {
        assert!(f.download_url.ends_with(&f.file_name) && f.sha256.len() == 64);
    }
}

#[test]
fn every_catalogue_entry_has_size_checksum_source_and_licence() {
    let cat = parse_catalogue(SEED).expect("valid");
    for a in &cat.artifacts {
        assert!(a.size_bytes > 0 && a.sha256.is_some(), "{}", a.id);
        assert!(
            !a.source_name.is_empty() && !a.license.is_empty(),
            "{}",
            a.id
        );
    }
}

#[test]
fn catalogue_seed_hinglish_swift_is_hinglish_only_and_takes_no_prompt() {
    let cat = parse_catalogue(SEED).expect("valid");
    let a = cat
        .artifacts
        .iter()
        .find(|a| a.id == SWIFT)
        .expect("swift is in the catalogue");
    assert_eq!(a.languages, ["hinglish"]);
    assert!(a.no_prompt, "any initial prompt breaks this model");
    assert!(a.sha256.is_some(), "downloads are verified");
    assert_eq!(a.file_name, "ggml-hinglish-swift.bin");
}
