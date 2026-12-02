use std::fmt;
use std::str::FromStr;

use serde::Serialize;
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::error::{AppError, AppErrorCode};

const PREFLIGHT_REFERENCE_PREFIX: &str = "merlin-preflight:credential:";
const PRODUCTION_REFERENCE_PREFIX: &str = "merlin:credential:";
const PREFLIGHT_KEYRING_SERVICE: &str = "com.merlin.preflight";
const PRODUCTION_KEYRING_SERVICE: &str = "com.merlin.credentials";

/// A strict, non-secret reference suitable for SQLite metadata.
///
/// Two namespaces exist: the Phase 0 preflight namespace used only by synthetic
/// proof code, and the production namespace used by resource API keys. Both are
/// parsed strictly, and a reference for one namespace is never accepted by the
/// other namespace's accessor.
#[derive(Clone, PartialEq, Eq, Hash, Serialize)]
pub struct CredentialReference(String);

impl CredentialReference {
    pub fn new_random() -> Self {
        Self(format!("{PREFLIGHT_REFERENCE_PREFIX}{}", Uuid::new_v4()))
    }

    pub fn new_production() -> Self {
        Self(format!("{PRODUCTION_REFERENCE_PREFIX}{}", Uuid::new_v4()))
    }

    pub fn parse(value: &str) -> Result<Self, AppError> {
        value.parse()
    }

    pub fn parse_preflight(value: &str) -> Result<Self, AppError> {
        let reference = Self::parse(value)?;
        if !reference.0.starts_with(PREFLIGHT_REFERENCE_PREFIX) {
            return Err(invalid_preflight_reference());
        }
        Ok(reference)
    }

    pub fn parse_production(value: &str) -> Result<Self, AppError> {
        let reference = Self::parse(value)?;
        if !reference.0.starts_with(PRODUCTION_REFERENCE_PREFIX) {
            return Err(invalid_production_reference());
        }
        Ok(reference)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    fn keyring_service(&self) -> Result<&'static str, AppError> {
        if self.0.starts_with(PREFLIGHT_REFERENCE_PREFIX) {
            Ok(PREFLIGHT_KEYRING_SERVICE)
        } else if self.0.starts_with(PRODUCTION_REFERENCE_PREFIX) {
            Ok(PRODUCTION_KEYRING_SERVICE)
        } else {
            Err(invalid_reference())
        }
    }
}

impl fmt::Debug for CredentialReference {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("CredentialReference")
            .field(&self.0)
            .finish()
    }
}

impl fmt::Display for CredentialReference {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl FromStr for CredentialReference {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let identifier = value
            .strip_prefix(PREFLIGHT_REFERENCE_PREFIX)
            .or_else(|| value.strip_prefix(PRODUCTION_REFERENCE_PREFIX))
            .ok_or_else(invalid_reference)?;
        let uuid = Uuid::parse_str(identifier).map_err(|_| invalid_reference())?;
        if uuid.get_version_num() != 4 || identifier != uuid.to_string() {
            return Err(invalid_reference());
        }
        Ok(Self(value.to_owned()))
    }
}

/// Store a synthetic preflight secret in the platform keyring.
/// This function is intentionally not a Tauri command.
pub fn set_preflight_secret(reference: &CredentialReference, secret: &str) -> Result<(), AppError> {
    CredentialReference::parse_preflight(reference.as_str())?;
    set_secret(reference, secret)
}

/// Read a preflight secret for native proof code only. Returned memory is zeroized on drop.
pub fn get_preflight_secret(
    reference: &CredentialReference,
) -> Result<Zeroizing<String>, AppError> {
    CredentialReference::parse_preflight(reference.as_str())?;
    get_secret(reference)
}

/// Delete only the exact credential identified by a validated preflight reference.
pub fn delete_preflight_secret(reference: &CredentialReference) -> Result<(), AppError> {
    CredentialReference::parse_preflight(reference.as_str())?;
    delete_secret(reference)
}

/// Store a production API secret. The raw value is never returned to a caller here.
pub fn set_production_secret(
    reference: &CredentialReference,
    secret: &str,
) -> Result<(), AppError> {
    CredentialReference::parse_production(reference.as_str())?;
    set_secret(reference, secret)
}

/// Read a production API secret for an explicit reveal or copy action.
/// Returned memory is zeroized on drop.
pub fn get_production_secret(
    reference: &CredentialReference,
) -> Result<Zeroizing<String>, AppError> {
    CredentialReference::parse_production(reference.as_str())?;
    get_secret(reference)
}

/// Delete a production credential. Only the explicit permanent-purge path may call this.
pub fn delete_production_secret(reference: &CredentialReference) -> Result<(), AppError> {
    CredentialReference::parse_production(reference.as_str())?;
    delete_secret(reference)
}

fn set_secret(reference: &CredentialReference, secret: &str) -> Result<(), AppError> {
    entry(reference)?
        .set_password(secret)
        .map_err(credential_error)
}

fn get_secret(reference: &CredentialReference) -> Result<Zeroizing<String>, AppError> {
    let secret = entry(reference)?.get_password().map_err(credential_error)?;
    Ok(Zeroizing::new(secret))
}

fn delete_secret(reference: &CredentialReference) -> Result<(), AppError> {
    entry(reference)?
        .delete_credential()
        .map_err(credential_error)
}

fn entry(reference: &CredentialReference) -> Result<keyring::Entry, AppError> {
    // Parsing again at the storage boundary keeps this check explicit even if construction changes.
    let parsed = CredentialReference::parse(reference.as_str())?;
    keyring::Entry::new(parsed.keyring_service()?, parsed.as_str()).map_err(credential_error)
}

fn credential_error(error: keyring::Error) -> AppError {
    let code = if matches!(error, keyring::Error::NoEntry) {
        AppErrorCode::CredentialNotFound
    } else {
        AppErrorCode::Credential
    };
    AppError::new(code, "Windows Credential Manager operation failed")
}

fn invalid_reference() -> AppError {
    AppError::new(
        AppErrorCode::InvalidCredentialReference,
        "credential reference is not a valid Merlin credential reference",
    )
}

fn invalid_preflight_reference() -> AppError {
    AppError::new(
        AppErrorCode::InvalidCredentialReference,
        "credential reference is not a valid preflight credential reference",
    )
}

fn invalid_production_reference() -> AppError {
    AppError::new(
        AppErrorCode::InvalidCredentialReference,
        "credential reference is not a valid production credential reference",
    )
}

#[cfg(test)]
mod tests {
    use super::credential_error;
    use crate::error::AppErrorCode;

    #[test]
    fn keyring_errors_map_to_content_free_codes() {
        assert_eq!(
            credential_error(keyring::Error::NoEntry).code,
            AppErrorCode::CredentialNotFound
        );
        let other = credential_error(keyring::Error::PlatformFailure(Box::new(
            std::io::Error::other("synthetic synthetic-secret-value"),
        )));
        assert_eq!(other.code, AppErrorCode::Credential);
        assert!(!other.message.contains("synthetic-secret-value"));
    }
}
