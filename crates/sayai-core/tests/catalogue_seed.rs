//! The shipped model catalogue must always pass the parser (T-030).

use std::collections::HashSet;

use sayai_core::catalogue::{parse_catalogue, Tier};

const SEED: &str = include_str!("../../../model-catalogue/catalogue.v1.json");

#[test]
fn catalogue_seed_parses_with_eight_unique_artifacts() {
    let cat = parse_catalogue(SEED).expect("shipped catalogue must be valid");
    assert_eq!(cat.schema_version, 1);
    assert_eq!(cat.artifacts.len(), 8);
    let ids: HashSet<_> = cat.artifacts.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(ids.len(), 8, "artifact ids must be unique");
    let files: HashSet<_> = cat.artifacts.iter().map(|a| a.file_name.as_str()).collect();
    assert_eq!(files.len(), 8, "file names must be unique");
}

#[test]
fn catalogue_seed_english_only_models_say_so() {
    let cat = parse_catalogue(SEED).expect("valid");
    for a in &cat.artifacts {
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
    for a in &cat.artifacts {
        assert!(
            a.download_url
                .starts_with("https://huggingface.co/ggerganov/whisper.cpp/resolve/main/"),
            "{} downloads from the pinned whisper.cpp repo",
            a.id
        );
        assert!(a.download_url.ends_with(&a.file_name), "{}", a.id);
    }
}
