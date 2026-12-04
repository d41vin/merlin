use serde::Serialize;

use crate::db::resource_accounts::{
    new_account_id, ResourceAccountRecord, ResourceAccountsRepository,
};
use crate::db::resources::{NewHistoryEvent, ResourceRecord, ResourcesRepository};
use crate::db::{utc_timestamp, AppDatabase};
use crate::error::{AppError, AppErrorCode};
use crate::services::resources::OwnershipStatus;

const MAX_LABEL_LENGTH: usize = 120;
const MAX_EMAIL_LENGTH: usize = 320;
const MAX_NOTES_LENGTH: usize = 10_000;

const EVENT_ACCOUNT_CREATED: &str = "account_created";
const EVENT_ACCOUNT_UPDATED: &str = "account_updated";
const EVENT_ACCOUNT_STATUS_CHANGED: &str = "account_status_changed";
const EVENT_ACCOUNT_ARCHIVED: &str = "account_archived";
const EVENT_ACCOUNT_RESTORED: &str = "account_restored";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountStatus {
    Active,
    Idle,
    Unassigned,
    Archived,
}

impl AccountStatus {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "active" => Some(Self::Active),
            "idle" => Some(Self::Idle),
            "unassigned" => Some(Self::Unassigned),
            "archived" => Some(Self::Archived),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Idle => "idle",
            Self::Unassigned => "unassigned",
            Self::Archived => "archived",
        }
    }

    pub fn can_establish_readiness(self) -> bool {
        matches!(self, Self::Active)
    }

    pub fn is_usable(self) -> bool {
        !matches!(self, Self::Archived)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceAccountSummary {
    pub id: String,
    pub resource_id: String,
    pub label: String,
    pub email: Option<String>,
    pub notes: String,
    pub status: AccountStatus,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ResourceAccountCreateInput {
    pub label: String,
    pub email: Option<String>,
    pub notes: String,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ResourceAccountUpdateInput {
    pub label: String,
    pub email: Option<String>,
    pub notes: String,
}

pub struct ResourceAccountService<'a> {
    resources: ResourcesRepository<'a>,
    accounts: ResourceAccountsRepository<'a>,
}

impl<'a> ResourceAccountService<'a> {
    pub fn new(database: &'a AppDatabase) -> Self {
        Self {
            resources: ResourcesRepository::new(database),
            accounts: ResourceAccountsRepository::new(database),
        }
    }

    pub fn create(
        &self,
        resource_id: &str,
        input: &ResourceAccountCreateInput,
    ) -> Result<ResourceAccountSummary, AppError> {
        let resource = self.resource(resource_id)?;
        ensure_resource_mutable(&resource)?;
        let label = validate_text(&input.label, MAX_LABEL_LENGTH, "account label")?;
        let email = normalize_email(input.email.as_deref())?;
        let notes = validate_optional_text(&input.notes, MAX_NOTES_LENGTH, "account notes")?;
        let status = AccountStatus::parse(&input.status)
            .ok_or_else(|| invalid_account("account status is invalid"))?;
        if status == AccountStatus::Archived {
            return Err(invalid_account(
                "create an account with an ordinary status; archiving is a separate action",
            ));
        }
        let timestamp = utc_timestamp()?;
        let record = ResourceAccountRecord {
            id: new_account_id(),
            resource_id: resource.id.clone(),
            label,
            email,
            notes,
            account_status: status.as_str().to_owned(),
            created_at: timestamp.clone(),
            updated_at: timestamp.clone(),
            archived_at: None,
            status_before_archive: None,
        };
        let event = NewHistoryEvent {
            event_type: EVENT_ACCOUNT_CREATED,
            summary: "Account created",
            metadata_json: "{}",
            occurred_at: &timestamp,
        };
        self.accounts.create(&record, &event)?;
        ResourceAccountSummary::from_record(&record)
    }

    pub fn update(
        &self,
        resource_id: &str,
        account_id: &str,
        input: &ResourceAccountUpdateInput,
    ) -> Result<ResourceAccountSummary, AppError> {
        let resource = self.resource(resource_id)?;
        ensure_resource_mutable(&resource)?;
        let current = self.account(resource_id, account_id)?;
        let label = validate_text(&input.label, MAX_LABEL_LENGTH, "account label")?;
        let email = normalize_email(input.email.as_deref())?;
        let notes = validate_optional_text(&input.notes, MAX_NOTES_LENGTH, "account notes")?;
        let timestamp = utc_timestamp()?;
        let record = ResourceAccountRecord {
            id: current.id.clone(),
            resource_id: current.resource_id.clone(),
            label,
            email,
            notes,
            account_status: current.account_status.clone(),
            created_at: current.created_at.clone(),
            updated_at: timestamp.clone(),
            archived_at: current.archived_at.clone(),
            status_before_archive: current.status_before_archive.clone(),
        };
        let event = NewHistoryEvent {
            event_type: EVENT_ACCOUNT_UPDATED,
            summary: "Account details updated",
            metadata_json: "{}",
            occurred_at: &timestamp,
        };
        if !self.accounts.update(&record, &event)? {
            return Err(invalid_account("account could not be updated"));
        }
        ResourceAccountSummary::from_record(&record)
    }

    pub fn set_status(
        &self,
        resource_id: &str,
        account_id: &str,
        status: &str,
    ) -> Result<ResourceAccountSummary, AppError> {
        let status = AccountStatus::parse(status)
            .ok_or_else(|| invalid_account("account status is invalid"))?;
        if status == AccountStatus::Archived {
            return self.archive(resource_id, account_id);
        }
        let resource = self.resource(resource_id)?;
        ensure_resource_mutable(&resource)?;
        let current = self.account(resource_id, account_id)?;
        if current.account_status == AccountStatus::Archived.as_str() {
            return self.restore_to(resource_id, &current, status);
        }
        if current.account_status == status.as_str() {
            return ResourceAccountSummary::from_record(&current);
        }
        let timestamp = utc_timestamp()?;
        let event = NewHistoryEvent {
            event_type: EVENT_ACCOUNT_STATUS_CHANGED,
            summary: match status {
                AccountStatus::Active => "Account status changed to Active",
                AccountStatus::Idle => "Account status changed to Idle",
                AccountStatus::Unassigned => "Account status changed to Unassigned",
                AccountStatus::Archived => unreachable!("archive is handled above"),
            },
            metadata_json: "{}",
            occurred_at: &timestamp,
        };
        if !self.accounts.set_status(
            resource_id,
            account_id,
            status.as_str(),
            &timestamp,
            &event,
        )? {
            return Err(invalid_account("account could not be updated"));
        }
        let updated = self.account(resource_id, account_id)?;
        ResourceAccountSummary::from_record(&updated)
    }

    /// Moves an account into the existing archived status and records the prior
    /// ordinary status for a deterministic restore.
    pub fn archive(
        &self,
        resource_id: &str,
        account_id: &str,
    ) -> Result<ResourceAccountSummary, AppError> {
        let resource = self.resource(resource_id)?;
        ensure_resource_mutable(&resource)?;
        let current = self.account(resource_id, account_id)?;
        if current.account_status == AccountStatus::Archived.as_str() {
            return ResourceAccountSummary::from_record(&current);
        }
        let prior =
            AccountStatus::parse(&current.account_status).ok_or_else(invalid_stored_account)?;
        if prior == AccountStatus::Archived {
            return Err(invalid_stored_account());
        }
        let timestamp = utc_timestamp()?;
        let event = NewHistoryEvent {
            event_type: EVENT_ACCOUNT_ARCHIVED,
            summary: "Account archived and moved to Trash",
            metadata_json: "{}",
            occurred_at: &timestamp,
        };
        if !self
            .accounts
            .archive(resource_id, account_id, &timestamp, prior.as_str(), &event)?
        {
            return Err(invalid_account("account could not be archived"));
        }
        let updated = self.account(resource_id, account_id)?;
        ResourceAccountSummary::from_record(&updated)
    }

    /// Restores an archived account to its recorded prior ordinary status. A
    /// missing or invalid prior value falls back deterministically to Unassigned.
    pub fn restore(
        &self,
        resource_id: &str,
        account_id: &str,
    ) -> Result<ResourceAccountSummary, AppError> {
        let resource = self.resource(resource_id)?;
        ensure_resource_mutable(&resource)?;
        let current = self.account(resource_id, account_id)?;
        if current.account_status != AccountStatus::Archived.as_str() {
            return ResourceAccountSummary::from_record(&current);
        }
        let status = restore_status(&current);
        self.restore_to(resource_id, &current, status)
    }

    fn restore_to(
        &self,
        resource_id: &str,
        current: &ResourceAccountRecord,
        status: AccountStatus,
    ) -> Result<ResourceAccountSummary, AppError> {
        if status == AccountStatus::Archived {
            return Err(invalid_account(
                "restore must return the account to an ordinary status",
            ));
        }
        let timestamp = utc_timestamp()?;
        let event = NewHistoryEvent {
            event_type: EVENT_ACCOUNT_RESTORED,
            summary: "Account restored from Trash",
            metadata_json: "{}",
            occurred_at: &timestamp,
        };
        if !self.accounts.restore(
            resource_id,
            &current.id,
            status.as_str(),
            &timestamp,
            &event,
        )? {
            return Err(invalid_account("account could not be restored"));
        }
        let updated = self.account(resource_id, &current.id)?;
        ResourceAccountSummary::from_record(&updated)
    }

    pub fn list(&self, resource_id: &str) -> Result<Vec<ResourceAccountSummary>, AppError> {
        self.resource(resource_id)?;
        self.accounts
            .list_for_resource(resource_id)?
            .iter()
            .map(ResourceAccountSummary::from_record)
            .collect()
    }

    fn resource(&self, resource_id: &str) -> Result<ResourceRecord, AppError> {
        self.resources
            .get(resource_id)?
            .ok_or_else(|| invalid_account("resource does not exist"))
    }

    fn account(
        &self,
        resource_id: &str,
        account_id: &str,
    ) -> Result<ResourceAccountRecord, AppError> {
        self.accounts
            .get(resource_id, account_id)?
            .ok_or_else(|| invalid_account("account does not exist"))
    }
}

impl ResourceAccountSummary {
    pub(crate) fn from_record(record: &ResourceAccountRecord) -> Result<Self, AppError> {
        Ok(Self {
            id: record.id.clone(),
            resource_id: record.resource_id.clone(),
            label: record.label.clone(),
            email: record.email.clone(),
            notes: record.notes.clone(),
            status: AccountStatus::parse(&record.account_status)
                .ok_or_else(invalid_stored_account)?,
            created_at: record.created_at.clone(),
            updated_at: record.updated_at.clone(),
        })
    }
}

pub(crate) fn ensure_resource_mutable(resource: &ResourceRecord) -> Result<(), AppError> {
    match OwnershipStatus::parse(&resource.ownership_status) {
        Some(OwnershipStatus::Archived) => Err(invalid_account(
            "archived resources are read-only until they are restored",
        )),
        Some(OwnershipStatus::Potential | OwnershipStatus::Owned) => Ok(()),
        None => Err(invalid_stored_account()),
    }
}

fn restore_status(account: &ResourceAccountRecord) -> AccountStatus {
    account
        .status_before_archive
        .as_deref()
        .and_then(AccountStatus::parse)
        .filter(|status| *status != AccountStatus::Archived)
        .unwrap_or(AccountStatus::Unassigned)
}

fn validate_text(value: &str, max_length: usize, label: &str) -> Result<String, AppError> {
    let value = value.trim();
    if value.is_empty() || value.len() > max_length || value.chars().any(char::is_control) {
        return Err(invalid_account(format!("{label} is invalid")));
    }
    Ok(value.to_owned())
}

fn validate_optional_text(value: &str, max_length: usize, label: &str) -> Result<String, AppError> {
    let value = value.trim();
    if value.len() > max_length || value.chars().any(char::is_control) {
        return Err(invalid_account(format!("{label} is invalid")));
    }
    Ok(value.to_owned())
}

fn normalize_email(value: Option<&str>) -> Result<Option<String>, AppError> {
    let Some(value) = value else {
        return Ok(None);
    };
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    if value.len() > MAX_EMAIL_LENGTH || value.chars().any(char::is_control) {
        return Err(invalid_account("account email is invalid"));
    }
    let mut parts = value.split('@');
    let local = parts.next().unwrap_or_default();
    let domain = parts.next().unwrap_or_default();
    if local.is_empty()
        || domain.is_empty()
        || parts.next().is_some()
        || value.chars().any(char::is_whitespace)
        || !domain.contains('.')
        || domain.starts_with('.')
        || domain.ends_with('.')
    {
        return Err(invalid_account("account email is invalid"));
    }
    Ok(Some(value.to_owned()))
}

fn invalid_account(message: impl Into<String>) -> AppError {
    AppError::new(AppErrorCode::InvalidResource, message)
}

fn invalid_stored_account() -> AppError {
    AppError::new(
        AppErrorCode::InvalidResource,
        "stored account data is invalid",
    )
}

#[cfg(test)]
mod tests {
    use super::{normalize_email, restore_status, AccountStatus, ResourceAccountRecord};

    fn archived_record(status_before_archive: Option<&str>) -> ResourceAccountRecord {
        ResourceAccountRecord {
            id: "account".to_owned(),
            resource_id: "resource".to_owned(),
            label: "Account".to_owned(),
            email: None,
            notes: String::new(),
            account_status: "archived".to_owned(),
            created_at: "2026-12-01T00:00:00Z".to_owned(),
            updated_at: "2026-12-01T00:00:00Z".to_owned(),
            archived_at: Some("2026-12-01T00:00:00Z".to_owned()),
            status_before_archive: status_before_archive.map(str::to_owned),
        }
    }

    #[test]
    fn account_restore_prior_status_falls_back_deterministically() {
        assert_eq!(
            restore_status(&archived_record(Some("active"))),
            AccountStatus::Active
        );
        assert_eq!(
            restore_status(&archived_record(Some("idle"))),
            AccountStatus::Idle
        );
        assert_eq!(
            restore_status(&archived_record(Some("unassigned"))),
            AccountStatus::Unassigned
        );
        for invalid in [None, Some("archived"), Some("enabled"), Some("")] {
            assert_eq!(
                restore_status(&archived_record(invalid)),
                AccountStatus::Unassigned,
                "{invalid:?}"
            );
        }
    }

    #[test]
    fn account_statuses_parse_exactly_and_only_active_establishes_readiness() {
        for (value, expected) in [
            ("active", AccountStatus::Active),
            ("idle", AccountStatus::Idle),
            ("unassigned", AccountStatus::Unassigned),
            ("archived", AccountStatus::Archived),
        ] {
            assert_eq!(AccountStatus::parse(value), Some(expected));
        }
        assert_eq!(AccountStatus::parse("enabled"), None);
        assert_eq!(AccountStatus::parse(""), None);
        assert!(AccountStatus::Active.can_establish_readiness());
        for status in [
            AccountStatus::Idle,
            AccountStatus::Unassigned,
            AccountStatus::Archived,
        ] {
            assert!(!status.can_establish_readiness());
        }
        assert!(!AccountStatus::Archived.is_usable());
        assert!(AccountStatus::Idle.is_usable());
    }

    #[test]
    fn email_is_optional_but_validated_when_present() {
        assert_eq!(normalize_email(None).expect("optional"), None);
        assert_eq!(normalize_email(Some("  ")).expect("blank"), None);
        assert_eq!(
            normalize_email(Some("  user@example.com ")).expect("valid"),
            Some("user@example.com".to_owned())
        );
        for invalid in [
            "user",
            "user@",
            "@example.com",
            "user@example",
            "a@b@example.com",
            "user name@example.com",
            "user@example.",
        ] {
            assert!(normalize_email(Some(invalid)).is_err(), "{invalid}");
        }
    }
}
