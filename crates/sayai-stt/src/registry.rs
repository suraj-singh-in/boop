//! Speech providers by id. The coordinator asks the registry for the active provider;
//! settings screens list and replace entries when the user configures providers.

use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

use sayai_core::error::{ErrorCode, SayAIError};

use crate::provider::SpeechProvider;

#[derive(Default)]
pub struct ProviderRegistry {
    providers: RwLock<BTreeMap<String, Arc<dyn SpeechProvider>>>,
}

impl ProviderRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds or replaces the provider with the same id (e.g. after a settings change).
    pub fn register(&self, provider: Arc<dyn SpeechProvider>) -> Result<(), SayAIError> {
        let id = provider.id().to_string();
        if id.is_empty() {
            return Err(SayAIError::new(
                ErrorCode::SettingsInvalid,
                "provider id is empty",
            ));
        }
        self.providers
            .write()
            .unwrap_or_else(|p| p.into_inner())
            .insert(id, provider);
        Ok(())
    }

    /// The provider with `id`, or `STT_PROVIDER_UNAVAILABLE` if none is configured.
    pub fn get(&self, id: &str) -> Result<Arc<dyn SpeechProvider>, SayAIError> {
        self.providers
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .get(id)
            .cloned()
            .ok_or_else(|| {
                SayAIError::new(
                    ErrorCode::SttProviderUnavailable,
                    "that speech provider is not set up",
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

    /// Ids in stable (sorted) order.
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
mod registry_tests {
    use super::*;
    use crate::MockSttProvider;

    #[test]
    fn register_get_replace_remove() {
        let r = ProviderRegistry::new();
        r.register(Arc::new(MockSttProvider::new("one"))).unwrap();
        r.register(Arc::new(MockSttProvider::new("two"))).unwrap(); // same id: replaced
        assert_eq!(r.ids(), [MockSttProvider::ID]);
        assert!(r.get(MockSttProvider::ID).is_ok());
        assert!(r.remove(MockSttProvider::ID));
        assert!(!r.remove(MockSttProvider::ID));
    }

    #[test]
    fn missing_provider_is_unavailable_with_its_id() {
        let e = ProviderRegistry::new().get("groq").err().unwrap();
        assert_eq!(e.code, ErrorCode::SttProviderUnavailable);
        assert_eq!(e.details["providerId"], "groq");
    }
}
