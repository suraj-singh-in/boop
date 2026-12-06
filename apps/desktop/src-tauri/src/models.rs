//! Model commands (T-039): the shipped catalogue and hardware-aware recommendations.

use std::sync::OnceLock;

use sayai_core::catalogue::{catalogue_entries, parse_catalogue, Catalogue, CatalogueEntry};
use sayai_core::error::SayAIError;
use sayai_core::hardware::HardwareProfile;
use sayai_core::recommend::{
    recommend, BenchmarkResult, Recommendation, RecommendationPolicy, RecommendationRequest,
};
use tauri::{AppHandle, Runtime, State};

use crate::hardware::{cached_profile, HardwareCache};

const CATALOGUE_JSON: &str = include_str!("../../../../model-catalogue/catalogue.v1.json");

/// The catalogue shipped inside the app, parsed once.
pub fn shipped_catalogue() -> Result<Catalogue, SayAIError> {
    static PARSED: OnceLock<Result<Catalogue, SayAIError>> = OnceLock::new();
    PARSED
        .get_or_init(|| parse_catalogue(CATALOGUE_JSON))
        .clone()
}

/// Pure recommendation for a profile. `benchmarks` are measured real-time factors of
/// installed models (see [`stored_benchmarks`]).
pub fn recommendations_for(
    profile: &HardwareProfile,
    catalogue: &Catalogue,
    request: &RecommendationRequest,
    benchmarks: &[BenchmarkResult],
) -> Recommendation {
    recommend(
        profile,
        catalogue,
        request,
        benchmarks,
        &RecommendationPolicy::default(),
    )
}

/// Latest measured speed of each installed model (T-074), for the recommendation.
pub fn stored_benchmarks(
    conn: &sayai_store::Connection,
) -> Result<Vec<BenchmarkResult>, SayAIError> {
    use sayai_store::repo::models;
    let mut out = Vec::new();
    for row in models::list(conn)? {
        if let Some(b) = models::latest_benchmark(conn, &row.artifact_id)? {
            out.push(BenchmarkResult {
                artifact_id: row.artifact_id,
                rtf: b.rtf,
            });
        }
    }
    Ok(out)
}

#[tauri::command]
pub async fn get_model_recommendations<R: Runtime>(
    app: AppHandle<R>,
    cache: State<'_, HardwareCache>,
    db: State<'_, crate::app_db::Db>,
    request: RecommendationRequest,
) -> Result<Recommendation, SayAIError> {
    let profile = cached_profile(&app, &cache).await?;
    let catalogue = shipped_catalogue()?;
    let benchmarks = {
        let conn = db.lock().unwrap_or_else(|p| p.into_inner());
        stored_benchmarks(&conn)?
    };
    Ok(recommendations_for(
        &profile,
        &catalogue,
        &request,
        &benchmarks,
    ))
}

/// The shipped catalogue as the UI shows it (names, sizes, source host, licence, checksum).
#[tauri::command]
pub fn get_model_catalogue() -> Result<Vec<CatalogueEntry>, SayAIError> {
    Ok(catalogue_entries(&shipped_catalogue()?))
}

#[cfg(test)]
mod recommendations_cmd {
    use super::*;

    fn profile(json: &str) -> HardwareProfile {
        serde_json::from_str(json).expect("fixture parses")
    }

    fn top_pick(json: &str) -> String {
        let catalogue = shipped_catalogue().expect("catalogue parses");
        recommendations_for(
            &profile(json),
            &catalogue,
            &RecommendationRequest::default(),
            &[],
        )
        .recommended
        .expect("a recommendation")
        .artifact_id
    }

    #[test]
    fn shipped_catalogue_has_ten_artifacts() {
        assert_eq!(shipped_catalogue().expect("parses").artifacts.len(), 10);
    }

    #[test]
    fn laptop_gets_turbo() {
        let json = include_str!("../../../../tests/fixtures/hardware/laptop_rtx3050_16gb.json");
        assert_eq!(top_pick(json), "whisper-large-v3-turbo-q5_0");
    }

    #[test]
    fn office_pc_gets_parakeet() {
        let json = include_str!("../../../../tests/fixtures/hardware/office_cpu_8gb.json");
        assert_eq!(top_pick(json), "parakeet-tdt-0.6b-v3-int8");
    }
}
