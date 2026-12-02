use std::fmt;
use std::sync::Arc;

use serde::Serialize;
use zeroize::Zeroizing;

use crate::db::api_keys::{new_api_key_id, ApiKeyRecord, ApiKeysRepository};
use crate::db::resource_accounts::{ResourceAccountRecord, ResourceAccountsRepository};
use crate::db::resources::{NewHistoryEvent, ResourceRecord, ResourcesRepository};
use crate::db::{utc_timestamp, AppDatabase};
use crate::error::{AppError, AppErrorCode};
use crate::security::clipboard::{ClipboardWriter, SystemClipboardWriter};
use crate::security::credentials::{
    get_production_secret, set_production_secret, CredentialReference,
};
use crate::security::secret_detection::detect_secrets;
use crate::services::resource_accounts::{ensure_resource_mutable, AccountStatus};

const MAX_LABEL_LENGTH: usize = 120;
const MAX_MASK_LENGTH: usize = 120;
const MAX_SECRET_LENGTH: usize = 8192;

const EVENT_CREDENTIAL_CREATED: &str = "credential_created";
const EVENT_CREDENTIAL_UPDATED: &str = "credential_updated";
const EVENT_CREDENTIAL_ARCHIVED: &str = "credential_archived";

/// Non-secret API-key metadata. The credential reference is deliberately not
/// serialized: the frontend never needs it and list responses stay minimal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeySummary {
    pub id: String,
    pub resource_id: String,
    pub account_id: String,
    pub label: String,
    pub masked_identifier: Option<String>,
    pub last_used_at: Option<String>,
    pub archived_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, PartialEq, Eq)]
pub struct ApiKeyCreateInput {
    pub label: String,
    pub masked_identifier: Option<String>,
    pub secret: Zeroizing<String>,
}

impl Default for ApiKeyCreateInput {
    fn default() -> Self {
        Self {
            label: String::new(),
            masked_identifier: None,
            secret: Zeroizing::new(String::new()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ApiKeyUpdateLabelInput {
    pub label: String,
}

/// An explicit reveal result. This is the only response type that contains a
/// secret, and only the explicit reveal command returns it.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyReveal {
    pub key: ApiKeySummary,
    pub secret: Zeroizing<String>,
}

impl ApiKeyReveal {
    pub fn secret(&self) -> &str {
        self.secret.as_str()
    }
}

impl fmt::Debug for ApiKeyReveal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ApiKeyReveal")
            .field("key", &self.key)
            .field("secret", &"[redacted]")
            .finish()
    }
}

pub struct ApiKeyService<'a> {
    resources: ResourcesRepository<'a>,
    accounts: ResourceAccountsRepository<'a>,
    keys: ApiKeysRepository<'a>,
    clipboard: Arc<dyn ClipboardWriter>,
}

impl<'a> ApiKeyService<'a> {
    pub fn new(database: &'a AppDatabase) -> Self {
        Self::with_clipboard(database, Arc::new(SystemClipboardWriter))
    }

    pub fn with_clipboard(database: &'a AppDatabase, clipboard: Arc<dyn ClipboardWriter>) -> Self {
        Self {
            resources: ResourcesRepository::new(database),
            accounts: ResourceAccountsRepository::new(database),
            keys: ApiKeysRepository::new(database),
            clipboard,
        }
    }

    pub fn create(
        &self,
        resource_id: &str,
        account_id: &str,
        input: &ApiKeyCreateInput,
    ) -> Result<ApiKeySummary, AppError> {
        let resource = self.resource(resource_id)?;
        ensure_resource_mutable(&resource)?;
        let account = self.account(resource_id, account_id)?;
        ensure_account_usable(&account)?;

        let label = validate_label(&input.label)?;
        let masked_identifier = normalize_masked_identifier(input.masked_identifier.as_deref())?;
        let secret = validate_secret(input.secret.as_str())?;
        ensure_hint_is_not_secret(&label, secret)?;
        if let Some(mask) = masked_identifier.as_deref() {
            ensure_hint_is_not_secret(mask, secret)?;
        }

        let timestamp = utc_timestamp()?;
        let reference = CredentialReference::new_production();
        // Write the secret before metadata so a committed row never points at a missing
        // credential. A later metadata failure can leave an unreferenced keyring entry, but
        // credentials are never deleted as a side effect of a failure (P4-M7 owns purge).
        set_production_secret(&reference, secret)?;
        let record = ApiKeyRecord {
            id: new_api_key_id(),
            resource_id: resource.id.clone(),
            account_id: account.id.clone(),
            label,
            credential_reference: reference.as_str().to_owned(),
            masked_identifier,
            last_used_at: None,
            archived_at: None,
            created_at: timestamp.clone(),
            updated_at: timestamp.clone(),
        };
        let event = NewHistoryEvent {
            event_type: EVENT_CREDENTIAL_CREATED,
            summary: "API key metadata added",
            metadata_json: "{}",
            occurred_at: &timestamp,
        };
        self.keys.create(&record, &event)?;
        ApiKeySummary::from_record(&record)
    }

    pub fn update_label(
        &self,
        resource_id: &str,
        account_id: &str,
        key_id: &str,
        input: &ApiKeyUpdateLabelInput,
    ) -> Result<ApiKeySummary, AppError> {
        let resource = self.resource(resource_id)?;
        ensure_resource_mutable(&resource)?;
        let account = self.account(resource_id, account_id)?;
        ensure_account_usable(&account)?;
        let current = self.key(resource_id, account_id, key_id)?;
        let label = validate_label(&input.label)?;
        ensure_hint_is_not_secret(&label, "")?;
        let timestamp = utc_timestamp()?;
        let record = ApiKeyRecord {
            label,
            updated_at: timestamp.clone(),
            ..current
        };
        let event = NewHistoryEvent {
            event_type: EVENT_CREDENTIAL_UPDATED,
            summary: "API key label updated",
            metadata_json: "{}",
            occurred_at: &timestamp,
        };
        if !self.keys.update_label(&record, &event)? {
            return Err(invalid_key("API key could not be updated"));
        }
        ApiKeySummary::from_record(&record)
    }

    pub fn archive(
        &self,
        resource_id: &str,
        account_id: &str,
        key_id: &str,
    ) -> Result<ApiKeySummary, AppError> {
        let resource = self.resource(resource_id)?;
        ensure_resource_mutable(&resource)?;
        let account = self.account(resource_id, account_id)?;
        ensure_account_usable(&account)?;
        let current = self.key(resource_id, account_id, key_id)?;
        if current.archived_at.is_some() {
            return ApiKeySummary::from_record(&current);
        }
        let timestamp = utc_timestamp()?;
        let event = NewHistoryEvent {
            event_type: EVENT_CREDENTIAL_ARCHIVED,
            summary: "API key archived",
            metadata_json: "{}",
            occurred_at: &timestamp,
        };
        if !self.keys.archive(
            resource_id,
            account_id,
            key_id,
            &timestamp,
            &timestamp,
            &event,
        )? {
            return Err(invalid_key("API key could not be archived"));
        }
        let archived = self.key(resource_id, account_id, key_id)?;
        ApiKeySummary::from_record(&archived)
    }

    pub fn list(
        &self,
        resource_id: &str,
        account_id: &str,
    ) -> Result<Vec<ApiKeySummary>, AppError> {
        self.resource(resource_id)?;
        self.account(resource_id, account_id)?;
        self.keys
            .list_for_account(resource_id, account_id)?
            .iter()
            .map(ApiKeySummary::from_record)
            .collect()
    }

    pub fn reveal(
        &self,
        resource_id: &str,
        account_id: &str,
        key_id: &str,
    ) -> Result<ApiKeyReveal, AppError> {
        let key = self.active_key(resource_id, account_id, key_id)?;
        let secret = get_production_secret(&CredentialReference::parse_production(
            &key.credential_reference,
        )?)?;
        Ok(ApiKeyReveal {
            key: ApiKeySummary::from_record(&key)?,
            secret,
        })
    }

    /// Hide never reads Credential Manager. It returns only non-secret metadata so the
    /// trusted UI can replace a previously revealed value with the masked summary.
    pub fn hide(
        &self,
        resource_id: &str,
        account_id: &str,
        key_id: &str,
    ) -> Result<ApiKeySummary, AppError> {
        ApiKeySummary::from_record(&self.key(resource_id, account_id, key_id)?)
    }

    pub fn copy(&self, resource_id: &str, account_id: &str, key_id: &str) -> Result<(), AppError> {
        let key = self.active_key(resource_id, account_id, key_id)?;
        let secret = get_production_secret(&CredentialReference::parse_production(
            &key.credential_reference,
        )?)?;
        self.clipboard.write_secret(secret.as_str())
    }

    fn active_key(
        &self,
        resource_id: &str,
        account_id: &str,
        key_id: &str,
    ) -> Result<ApiKeyRecord, AppError> {
        let resource = self.resource(resource_id)?;
        ensure_resource_mutable(&resource)?;
        let account = self.account(resource_id, account_id)?;
        ensure_account_usable(&account)?;
        let key = self.key(resource_id, account_id, key_id)?;
        if key.archived_at.is_some() {
            return Err(invalid_key(
                "archived API keys cannot be revealed or copied",
            ));
        }
        Ok(key)
    }

    fn resource(&self, resource_id: &str) -> Result<ResourceRecord, AppError> {
        self.resources
            .get(resource_id)?
            .ok_or_else(|| invalid_resource("resource does not exist"))
    }

    fn account(
        &self,
        resource_id: &str,
        account_id: &str,
    ) -> Result<ResourceAccountRecord, AppError> {
        self.accounts
            .get(resource_id, account_id)?
            .ok_or_else(|| invalid_resource("account does not exist"))
    }

    fn key(
        &self,
        resource_id: &str,
        account_id: &str,
        key_id: &str,
    ) -> Result<ApiKeyRecord, AppError> {
        self.keys
            .get(resource_id, account_id, key_id)?
            .ok_or_else(|| invalid_key("API key does not exist"))
    }
}

impl ApiKeySummary {
    pub(crate) fn from_record(record: &ApiKeyRecord) -> Result<Self, AppError> {
        // The stored reference is non-secret, but it must always be a valid
        // production reference. Invalid stored data fails closed.
        CredentialReference::parse_production(&record.credential_reference)
            .map_err(|_| invalid_stored_key())?;
        Ok(Self {
            id: record.id.clone(),
            resource_id: record.resource_id.clone(),
            account_id: record.account_id.clone(),
            label: record.label.clone(),
            masked_identifier: record.masked_identifier.clone(),
            last_used_at: record.last_used_at.clone(),
            archived_at: record.archived_at.clone(),
            created_at: record.created_at.clone(),
            updated_at: record.updated_at.clone(),
        })
    }
}

fn ensure_account_usable(account: &ResourceAccountRecord) -> Result<(), AppError> {
    let status = AccountStatus::parse(&account.account_status).ok_or_else(invalid_stored_key)?;
    if !status.is_usable() {
        return Err(invalid_key(
            "archived accounts are read-only until they are restored; API key actions are hidden",
        ));
    }
    Ok(())
}

fn validate_label(value: &str) -> Result<String, AppError> {
    let value = value.trim();
    if value.is_empty() || value.len() > MAX_LABEL_LENGTH || value.chars().any(char::is_control) {
        return Err(invalid_key("API key label is invalid"));
    }
    Ok(value.to_owned())
}

fn normalize_masked_identifier(value: Option<&str>) -> Result<Option<String>, AppError> {
    let Some(value) = value else {
        return Ok(None);
    };
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    if value.len() > MAX_MASK_LENGTH || value.chars().any(char::is_control) {
        return Err(invalid_key("API key masked hint is invalid"));
    }
    Ok(Some(value.to_owned()))
}

fn validate_secret(value: &str) -> Result<&str, AppError> {
    let value = value.trim();
    if value.is_empty() || value.len() > MAX_SECRET_LENGTH || value.chars().any(char::is_control) {
        return Err(invalid_key("API key value is invalid"));
    }
    Ok(value)
}

fn ensure_hint_is_not_secret(hint: &str, secret: &str) -> Result<(), AppError> {
    if !secret.is_empty() && hint.contains(secret) {
        return Err(invalid_key(
            "API key label or masked hint must not contain the key value",
        ));
    }
    if !detect_secrets(hint.as_bytes()).is_empty() {
        return Err(invalid_key(
            "API key label or masked hint must not contain secret material",
        ));
    }
    Ok(())
}

fn invalid_key(message: impl Into<String>) -> AppError {
    AppError::new(AppErrorCode::InvalidApiKey, message)
}

fn invalid_resource(message: impl Into<String>) -> AppError {
    AppError::new(AppErrorCode::InvalidResource, message)
}

fn invalid_stored_key() -> AppError {
    AppError::new(
        AppErrorCode::InvalidApiKey,
        "stored API key metadata is invalid",
    )
}

#[cfg(test)]
mod tests {
    use zeroize::Zeroizing;

    use super::{
        ensure_hint_is_not_secret, normalize_masked_identifier, validate_label, validate_secret,
        ApiKeySummary,
    };

    #[test]
    fn label_and_mask_validation_is_strict_and_content_free() {
        assert_eq!(
            validate_label("  Primary key ").expect("label"),
            "Primary key"
        );
        for invalid in ["", "   ", "line\nbreak", "tab\tvalue"] {
            let error = validate_label(invalid).expect_err("invalid label");
            assert!(
                invalid.is_empty() || !error.message.contains(invalid),
                "error leaked the supplied label"
            );
        }
        assert_eq!(normalize_masked_identifier(None).expect("none"), None);
        assert_eq!(
            normalize_masked_identifier(Some("  ")).expect("blank"),
            None
        );
        assert_eq!(
            normalize_masked_identifier(Some(" sk-...abcd ")).expect("mask"),
            Some("sk-...abcd".to_owned())
        );
        assert!(normalize_masked_identifier(Some("bad\nmask")).is_err());
        assert!(normalize_masked_identifier(Some(&"x".repeat(121))).is_err());
    }

    #[test]
    fn secret_validation_trims_outer_whitespace_but_rejects_controls() {
        assert_eq!(
            validate_secret("  synthetic-api-key-value\n").expect("secret"),
            "synthetic-api-key-value"
        );
        for invalid in ["", "   ", "line\nbreak", "null\0byte"] {
            assert!(validate_secret(invalid).is_err(), "{invalid:?}");
        }
        assert!(validate_secret(&"x".repeat(8193)).is_err());
    }

    #[test]
    fn label_and_mask_never_accept_the_key_or_detected_secret_material() {
        let secret = "synthetic-api-key-value";
        assert!(ensure_hint_is_not_secret(secret, secret).is_err());
        assert!(ensure_hint_is_not_secret("prefix-synthetic-api-key-value", secret).is_err());
        assert!(
            ensure_hint_is_not_secret("sk-proj-abcdefghijklmnopqrstuvwxyz012345", secret).is_err()
        );
        assert!(ensure_hint_is_not_secret("Primary key", secret).is_ok());
        assert!(ensure_hint_is_not_secret("sk-...abcd", secret).is_ok());
    }

    #[test]
    fn summary_serialization_never_contains_a_secret_field() {
        let summary = ApiKeySummary {
            id: "11111111-1111-4111-8111-111111111111".to_owned(),
            resource_id: "22222222-2222-4222-8222-222222222222".to_owned(),
            account_id: "33333333-3333-4333-8333-333333333333".to_owned(),
            label: "Primary key".to_owned(),
            masked_identifier: Some("sk-...abcd".to_owned()),
            last_used_at: None,
            archived_at: None,
            created_at: "2026-12-02T00:00:00Z".to_owned(),
            updated_at: "2026-12-02T00:00:00Z".to_owned(),
        };
        let json = serde_json::to_string(&summary).expect("serialize summary");
        assert!(!json.contains("secret"));
        assert!(!json.contains("credentialReference"));
        assert!(json.contains("\"lastUsedAt\":null"));
    }

    #[test]
    fn reveal_debug_redacts_the_secret() {
        let reveal = super::ApiKeyReveal {
            key: ApiKeySummary {
                id: "key".to_owned(),
                resource_id: "resource".to_owned(),
                account_id: "account".to_owned(),
                label: "Key".to_owned(),
                masked_identifier: None,
                last_used_at: None,
                archived_at: None,
                created_at: "2026-12-02T00:00:00Z".to_owned(),
                updated_at: "2026-12-02T00:00:00Z".to_owned(),
            },
            secret: Zeroizing::new("synthetic-secret-value".to_owned()),
        };
        let debug = format!("{reveal:?}");
        assert!(debug.contains("[redacted]"));
        assert!(!debug.contains("synthetic-secret-value"));
    }
}
