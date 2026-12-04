//! AI providers by id. Settings add and replace entries; actions ask for one by id.

use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

use sayai_core::error::{ErrorCode, SayAIError};

use crate::provider::AiProvider;

#[derive(Default)]
pub struct AiRegistry {
    providers: RwLock<BTreeMap<String, Arc<dyn AiProvider>>>,
}

impl AiRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds or replaces the provider with the same id.
    pub fn register(&self, provider: Arc<dyn AiProvider>) -> Result<(), SayAIError> {
        let id = provider.id().to_string();
        if id.is_empty() {
            return Err(SayAIError::new(
                ErrorCode::SettingsInvalid,
                "AI provider id is empty",
            ));
        }
        self.providers
            .write()
            .unwrap_or_else(|p| p.into_inner())
            .insert(id, provider);
        Ok(())
    }

    /// The provider with `id`, or `AI_PROVIDER_UNAVAILABLE` if none is set up.
    pub fn get(&self, id: &str) -> Result<Arc<dyn AiProvider>, SayAIError> {
        self.providers
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .get(id)
            .cloned()
            .ok_or_else(|| {
                SayAIError::new(
                    ErrorCode::AiProviderUnavailable,
                    "That AI provider is not set up. Add it in Settings → AI.",
                )
                .with_detail("providerId", id)
            })
    }

    pub fn remove(&self, id: &str) -> bool {
        self.providers
            .write()
            .unwrap_or_else(|p| p.into_inner())
            .remove(id)
            .is_some()
    }

    pub fn ids(&self) -> Vec<String> {
        self.providers
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .keys()
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock::MockAiProvider;

    #[test]
    fn register_get_replace_remove() {
        let r = AiRegistry::new();
        r.register(Arc::new(MockAiProvider::new("a"))).unwrap();
        assert_eq!(r.ids(), vec!["mock-ai".to_string()]);
        assert_eq!(r.get("mock-ai").unwrap().id(), "mock-ai");
        r.register(Arc::new(MockAiProvider::new("b"))).unwrap();
        assert_eq!(r.ids().len(), 1, "same id replaces");
        assert!(r.remove("mock-ai"));
        assert!(!r.remove("mock-ai"));
        let err = r.get("mock-ai").err().unwrap();
        assert_eq!(err.code, ErrorCode::AiProviderUnavailable);
    }
}
