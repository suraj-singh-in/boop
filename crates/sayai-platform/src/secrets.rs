//! Credential vault access (SECURITY_PRIVACY §4): Windows Credential Manager via
//! `keyring`, service `SayAI` (kept after the rename to Boop), account = `secret_ref`. If the vault is unavailable
//! keys are refused (`SECRET_STORE_UNAVAILABLE`) — never stored in plain text.
//!
//! Error messages here never contain the secret.

use std::collections::HashMap;
use std::sync::Mutex;

use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::secrets::{mask, validate_secret_ref, validate_secret_value, SecretStatus};

pub trait SecretStore: Send + Sync {
    fn set(&self, secret_ref: &str, value: &str) -> Result<(), SayAIError>;
    /// `Ok(None)` when no secret is stored under this reference.
    fn get(&self, secret_ref: &str) -> Result<Option<String>, SayAIError>;
    /// Deleting a missing secret is not an error.
    fn delete(&self, secret_ref: &str) -> Result<(), SayAIError>;
}

#[cfg(target_os = "macos")]
const VAULT_NAME: &str = "The macOS Keychain";
#[cfg(not(target_os = "macos"))]
const VAULT_NAME: &str = "Windows Credential Manager";

fn unavailable(what: &str) -> SayAIError {
    SayAIError::new(
        ErrorCode::SecretStoreUnavailable,
        format!("{VAULT_NAME} is unavailable ({what}); the key was not saved"),
    )
}

/// Validates, stores, and returns the display mask.
pub fn set_secret(
    store: &dyn SecretStore,
    secret_ref: &str,
    value: &str,
) -> Result<String, SayAIError> {
    validate_secret_ref(secret_ref)?;
    validate_secret_value(value)?;
    let trimmed = value.trim();
    store.set(secret_ref, trimmed)?;
    Ok(mask(trimmed))
}

/// Whether a secret exists, with its mask (computed here; the value never leaves Rust).
pub fn secret_status(
    store: &dyn SecretStore,
    secret_ref: &str,
) -> Result<SecretStatus, SayAIError> {
    validate_secret_ref(secret_ref)?;
    Ok(match store.get(secret_ref)? {
        Some(v) => SecretStatus {
            exists: true,
            mask: Some(mask(&v)),
        },
        None => SecretStatus {
            exists: false,
            mask: None,
        },
    })
}

pub fn delete_secret(store: &dyn SecretStore, secret_ref: &str) -> Result<(), SayAIError> {
    validate_secret_ref(secret_ref)?;
    store.delete(secret_ref)
}

/// The real vault.
#[derive(Debug, Default)]
pub struct VaultStore;

#[cfg(any(windows, target_os = "macos"))]
impl SecretStore for VaultStore {
    fn set(&self, secret_ref: &str, value: &str) -> Result<(), SayAIError> {
        keyring::Entry::new(sayai_core::secrets::SERVICE, secret_ref)
            .and_then(|e| e.set_password(value))
            .map_err(|_| unavailable("write failed"))
    }

    fn get(&self, secret_ref: &str) -> Result<Option<String>, SayAIError> {
        let entry = keyring::Entry::new(sayai_core::secrets::SERVICE, secret_ref)
            .map_err(|_| unavailable("open failed"))?;
        match entry.get_password() {
            Ok(v) => Ok(Some(v)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(_) => Err(unavailable("read failed")),
        }
    }

    fn delete(&self, secret_ref: &str) -> Result<(), SayAIError> {
        let entry = keyring::Entry::new(sayai_core::secrets::SERVICE, secret_ref)
            .map_err(|_| unavailable("open failed"))?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(unavailable("delete failed")),
        }
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
impl SecretStore for VaultStore {
    fn set(&self, _: &str, _: &str) -> Result<(), SayAIError> {
        Err(unavailable("not supported on this OS yet"))
    }
    fn get(&self, _: &str) -> Result<Option<String>, SayAIError> {
        Err(unavailable("not supported on this OS yet"))
    }
    fn delete(&self, _: &str) -> Result<(), SayAIError> {
        Err(unavailable("not supported on this OS yet"))
    }
}

/// In-memory store for tests and previews.
#[derive(Debug, Default)]
pub struct MemoryStore(Mutex<HashMap<String, String>>);

impl SecretStore for MemoryStore {
    fn set(&self, secret_ref: &str, value: &str) -> Result<(), SayAIError> {
        self.0
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .insert(secret_ref.into(), value.into());
        Ok(())
    }
    fn get(&self, secret_ref: &str) -> Result<Option<String>, SayAIError> {
        Ok(self
            .0
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(secret_ref)
            .cloned())
    }
    fn delete(&self, secret_ref: &str) -> Result<(), SayAIError> {
        self.0
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(secret_ref);
        Ok(())
    }
}

#[cfg(test)]
mod secrets_tests {
    use super::*;

    const KEY: &str = "sk-ant-api03-TESTKEY-0000000000000000-a1b2";

    #[test]
    fn set_status_delete_round_trip() {
        let s = MemoryStore::default();
        assert_eq!(
            set_secret(&s, "provider/claude", &format!("  {KEY}\n")).unwrap(),
            "sk-ant-…a1b2"
        );
        assert_eq!(
            s.get("provider/claude").unwrap().as_deref(),
            Some(KEY),
            "stored trimmed"
        );
        let st = secret_status(&s, "provider/claude").unwrap();
        assert!(st.exists);
        assert_eq!(st.mask.as_deref(), Some("sk-ant-…a1b2"));
        delete_secret(&s, "provider/claude").unwrap();
        delete_secret(&s, "provider/claude").unwrap(); // idempotent
        assert!(!secret_status(&s, "provider/claude").unwrap().exists);
    }

    #[test]
    fn invalid_input_never_reaches_the_store_or_the_message() {
        let s = MemoryStore::default();
        let e = set_secret(&s, "Bad Ref", KEY).unwrap_err();
        assert!(!e.message.contains(KEY));
        let e = set_secret(&s, "provider/x", "   ").unwrap_err();
        assert_eq!(e.code, ErrorCode::SettingsInvalid);
        assert!(s.0.lock().unwrap().is_empty());
    }

    #[test]
    fn status_json_has_no_secret() {
        let s = MemoryStore::default();
        set_secret(&s, "provider/claude", KEY).unwrap();
        let json = serde_json::to_string(&secret_status(&s, "provider/claude").unwrap()).unwrap();
        assert!(!json.contains("TESTKEY"), "{json}");
    }

    /// Touches the real Windows Credential Manager (writes, reads, deletes a test
    /// entry). Run manually: `cargo test -p sayai-platform vault -- --ignored`.
    #[cfg(windows)]
    #[test]
    #[ignore = "writes to the real credential vault"]
    fn vault_round_trip_on_this_machine() {
        let s = VaultStore;
        let r = "test/sayai-vault-check";
        set_secret(&s, r, KEY).unwrap();
        assert_eq!(s.get(r).unwrap().as_deref(), Some(KEY));
        delete_secret(&s, r).unwrap();
        assert_eq!(s.get(r).unwrap(), None);
    }
}
