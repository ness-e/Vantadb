//! OS keychain-backed secret storage (Batch B4).
//!
//! Tokens for server connection profiles are kept out of `localStorage`
//! (`vanta.connections.v1`) and stored in the platform credential store
//! (Credential Manager / Keychain / Secret Service) via the `keyring` crate
//! under the service `com.vantadb.desktop`, one entry per alias
//! (`conn-token:<profileId>` from the frontend).

use crate::error::VantaError;

/// Keyring service namespace for all Vanta Studio secrets.
pub const SECRET_SERVICE: &str = "com.vantadb.desktop";

/// Maximum alias length (keeps keyring account names bounded).
pub const MAX_ALIAS_LEN: usize = 128;

/// Validate an alias: non-empty, max 128 chars, charset `[A-Za-z0-9:_-]`.
/// Pure — unit-tested without touching the keyring backend (headless CI has
/// no credential store).
pub fn validate_alias(alias: &str) -> Result<(), VantaError> {
    if alias.is_empty() || alias.len() > MAX_ALIAS_LEN {
        return Err(VantaError::Other(format!(
            "invalid secret alias: must be 1..={MAX_ALIAS_LEN} chars"
        )));
    }
    let ok = alias
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b':' || b == b'_' || b == b'-');
    if !ok {
        return Err(VantaError::Other(
            "invalid secret alias: charset [A-Za-z0-9:_-]".to_string(),
        ));
    }
    Ok(())
}

fn entry(alias: &str) -> Result<keyring::Entry, VantaError> {
    validate_alias(alias)?;
    keyring::Entry::new(SECRET_SERVICE, alias)
        .map_err(|e| VantaError::Other(format!("keychain backend: {e}")))
}

/// Store (or overwrite) the secret under `alias`.
#[tauri::command]
pub fn vanta_secret_set(alias: String, secret: String) -> Result<(), VantaError> {
    entry(&alias)?
        .set_password(&secret)
        .map_err(|e| VantaError::Other(format!("keychain set: {e}")))
}

/// Read the secret under `alias`; `None` when no entry exists.
#[tauri::command]
pub fn vanta_secret_get(alias: String) -> Result<Option<String>, VantaError> {
    let e = entry(&alias)?;
    match e.get_password() {
        Ok(pw) => Ok(Some(pw)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(err) => Err(VantaError::Other(format!("keychain get: {err}"))),
    }
}

/// Delete the secret under `alias`; missing entries are a no-op success.
#[tauri::command]
pub fn vanta_secret_delete(alias: String) -> Result<(), VantaError> {
    let e = entry(&alias)?;
    match e.delete_credential() {
        Ok(()) => Ok(()),
        Err(keyring::Error::NoEntry) => Ok(()),
        Err(err) => Err(VantaError::Other(format!("keychain delete: {err}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_aliases_pass() {
        for a in ["a", "conn-token:abc-123_X", "A:0-_", &"x".repeat(128)] {
            assert!(validate_alias(a).is_ok(), "{a}");
        }
    }

    #[test]
    fn invalid_aliases_fail() {
        // Empty, too long, bad charset (spaces, slashes, dots, unicode).
        let cases = [
            "",
            &"x".repeat(129),
            "has space",
            "a/b",
            "a.b",
            "áccent",
            "semi;colon",
        ];
        for a in cases {
            assert!(validate_alias(a).is_err(), "{a}");
        }
    }
}
