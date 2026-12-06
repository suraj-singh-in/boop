//! Models made for one language (Hinglish): which installed one a session should use,
//! and whether it takes an initial prompt. Driven by catalogue data (`languages`,
//! `no_prompt`), never by model id.

use std::path::PathBuf;

use sayai_core::catalogue::Catalogue;
use sayai_store::repo::models;

use super::{lock, ModelManager};

/// An installed model for a language: artifact id, file, and whether it must get no prompt.
pub type LanguageModel = (String, PathBuf, bool);

/// The first installed artifact whose catalogue `languages` lists `language`.
/// `installed` is `(artifact id, file)` of models that are installed and on disk.
pub fn language_model_in(
    catalogue: &Catalogue,
    installed: &[(String, PathBuf)],
    language: &str,
) -> Option<LanguageModel> {
    catalogue
        .artifacts
        .iter()
        .filter(|a| a.languages.iter().any(|l| l == language))
        .find_map(|a| {
            installed
                .iter()
                .find(|(id, _)| *id == a.id)
                .map(|(id, path)| (id.clone(), path.clone(), a.no_prompt))
        })
}

impl ModelManager {
    /// An installed model made for `language`, if any (e.g. the Hinglish model).
    pub fn installed_model_for_language(&self, language: &str) -> Option<LanguageModel> {
        let catalogue = crate::models::shipped_catalogue().ok()?;
        let installed: Vec<(String, PathBuf)> = models::list(&lock(&self.db))
            .ok()?
            .into_iter()
            .filter(|m| m.status == "installed")
            .map(|m| (m.artifact_id, PathBuf::from(m.file_path)))
            .filter(|(_, p)| p.is_file())
            .collect();
        language_model_in(&catalogue, &installed, language)
    }

    /// True when the catalogue says this model must never get an initial prompt.
    pub fn model_takes_no_prompt(&self, artifact_id: &str) -> bool {
        crate::models::shipped_catalogue()
            .ok()
            .and_then(|c| c.artifacts.into_iter().find(|a| a.id == artifact_id))
            .is_some_and(|a| a.no_prompt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shipped() -> Catalogue {
        crate::models::shipped_catalogue().expect("catalogue parses")
    }

    fn file(id: &str) -> (String, PathBuf) {
        (id.to_string(), PathBuf::from(format!("/m/{id}.bin")))
    }

    #[test]
    fn finds_the_installed_hinglish_model_and_its_no_prompt_flag() {
        let installed = [file("whisper-base"), file("whisper-hinglish-swift")];
        let (id, path, no_prompt) =
            language_model_in(&shipped(), &installed, "hinglish").expect("found");
        assert_eq!(id, "whisper-hinglish-swift");
        assert_eq!(path, PathBuf::from("/m/whisper-hinglish-swift.bin"));
        assert!(no_prompt);
    }

    #[test]
    fn none_when_the_language_model_is_not_installed() {
        let installed = [file("whisper-base"), file("whisper-small-en")];
        assert!(language_model_in(&shipped(), &installed, "hinglish").is_none());
    }
}
