use std::collections::HashSet;
use std::sync::Arc;

use serde::Serialize;
use time::format_description::well_known::Rfc3339;
use time::{Duration, OffsetDateTime};

use crate::db::allowances::AllowancesRepository;
use crate::db::api_keys::{ApiKeyRecord, ApiKeysRepository};
use crate::db::resource_accounts::{ResourceAccountRecord, ResourceAccountsRepository};
use crate::db::resource_allocations::ResourceAllocationsRepository;
use crate::db::resources::{NewHistoryEvent, ResourceRecord, ResourcesRepository};
use crate::db::{utc_timestamp, AppDatabase};
use crate::error::{AppError, AppErrorCode};
use crate::security::credentials::{delete_production_secret, CredentialReference};
use crate::services::allowances::{AllowanceService, AllowanceSummary};
use crate::services::resource_accounts::{
    AccountStatus, ResourceAccountService, ResourceAccountSummary,
};
use crate::services::resource_attachments::ResourceAttachmentService;
use crate::services::resources::{OwnershipStatus, ResourceService, ResourceSummary};

pub const TRASH_RETENTION_DAYS: i64 = 30;
const MAX_ARCHIVE_REASON_LENGTH: usize = 2000;

const EVENT_RESOURCE_ARCHIVED: &str = "resource_archived";
const EVENT_RESOURCE_RESTORED: &str = "resource_restored";

/// Deletes one production credential entry. Implementations must map an already
/// missing entry to success so a retry after a partial purge is safe.
pub trait CredentialDeleter: Send + Sync {
    fn delete(&self, reference: &CredentialReference) -> Result<(), AppError>;
}

struct SystemCredentialDeleter;

impl CredentialDeleter for SystemCredentialDeleter {
    fn delete(&self, reference: &CredentialReference) -> Result<(), AppError> {
        match delete_production_secret(reference) {
            Ok(()) => Ok(()),
            Err(error) if error.code == AppErrorCode::CredentialNotFound => Ok(()),
            Err(error) => Err(error),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TrashEntryKind {
    Resource,
    Account,
    Allowance,
}

impl TrashEntryKind {
    fn rank(self) -> u8 {
        match self {
            Self::Resource => 0,
            Self::Account => 1,
            Self::Allowance => 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrashEntrySummary {
    pub kind: TrashEntryKind,
    pub id: String,
    pub resource_id: String,
    pub resource_name: String,
    pub label: String,
    pub trashed_at: String,
    pub purge_after: String,
    pub purge_eligible: bool,
    pub blocked_reason: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PurgeCounts {
    pub credentials: u64,
    pub accounts: u64,
    pub allowances: u64,
    pub usage_records: u64,
    pub models: u64,
    pub allocations: u64,
    pub references: u64,
    pub history_events: u64,
    pub launch_actions: u64,
    pub attachments: u64,
    pub attachment_revisions: u64,
    pub attachment_trash: u64,
    pub attachment_pending_exports: u64,
    pub attachment_external_exports: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PurgeResult {
    pub kind: TrashEntryKind,
    pub id: String,
    pub resource_id: String,
    pub label: String,
    pub counts: PurgeCounts,
    pub external_locations: Vec<String>,
}

pub struct ResourceLifecycleService<'a> {
    database: &'a AppDatabase,
    resources: ResourcesRepository<'a>,
    accounts: ResourceAccountsRepository<'a>,
    allowances: AllowancesRepository<'a>,
    allocations: ResourceAllocationsRepository<'a>,
    api_keys: ApiKeysRepository<'a>,
    credentials: Arc<dyn CredentialDeleter>,
}

impl<'a> ResourceLifecycleService<'a> {
    pub fn new(database: &'a AppDatabase) -> Self {
        Self::with_credential_deleter(database, Arc::new(SystemCredentialDeleter))
    }

    pub fn with_credential_deleter(
        database: &'a AppDatabase,
        credentials: Arc<dyn CredentialDeleter>,
    ) -> Self {
        Self {
            database,
            resources: ResourcesRepository::new(database),
            accounts: ResourceAccountsRepository::new(database),
            allowances: AllowancesRepository::new(database),
            allocations: ResourceAllocationsRepository::new(database),
            api_keys: ApiKeysRepository::new(database),
            credentials,
        }
    }

    pub fn archive_resource(
        &self,
        resource_id: &str,
        reason: Option<&str>,
    ) -> Result<ResourceSummary, AppError> {
        let current = self.resource_record(resource_id)?;
        let ownership = OwnershipStatus::parse(&current.ownership_status)
            .ok_or_else(invalid_lifecycle_stored)?;
        if ownership == OwnershipStatus::Archived {
            return self.resource_summary(resource_id);
        }
        let reason = validate_reason(reason)?;
        let timestamp = utc_timestamp()?;
        let event = NewHistoryEvent {
            event_type: EVENT_RESOURCE_ARCHIVED,
            summary: "Resource archived and moved to Trash",
            metadata_json: "{}",
            occurred_at: &timestamp,
        };
        if !self.resources.archive(
            resource_id,
            &timestamp,
            reason.as_deref(),
            ownership.as_str(),
            &event,
        )? {
            return Err(invalid_lifecycle("resource could not be archived"));
        }
        self.resource_summary(resource_id)
    }

    pub fn restore_resource(&self, resource_id: &str) -> Result<ResourceSummary, AppError> {
        let current = self.resource_record(resource_id)?;
        if current.ownership_status != OwnershipStatus::Archived.as_str() {
            return Err(invalid_lifecycle("resource is not archived"));
        }
        let restored = restore_ownership(&current);
        let timestamp = utc_timestamp()?;
        let event = NewHistoryEvent {
            event_type: EVENT_RESOURCE_RESTORED,
            summary: "Resource restored from Trash",
            metadata_json: "{}",
            occurred_at: &timestamp,
        };
        if !self
            .resources
            .restore(resource_id, restored.as_str(), &timestamp, &event)?
        {
            return Err(invalid_lifecycle("resource could not be restored"));
        }
        self.resource_summary(resource_id)
    }

    pub fn archive_account(
        &self,
        resource_id: &str,
        account_id: &str,
    ) -> Result<ResourceAccountSummary, AppError> {
        ResourceAccountService::new(self.database).archive(resource_id, account_id)
    }

    pub fn restore_account(
        &self,
        resource_id: &str,
        account_id: &str,
    ) -> Result<ResourceAccountSummary, AppError> {
        ResourceAccountService::new(self.database).restore(resource_id, account_id)
    }

    pub fn trash_allowance(
        &self,
        resource_id: &str,
        allowance_id: &str,
        reason: Option<&str>,
    ) -> Result<AllowanceSummary, AppError> {
        let reason = validate_reason(reason)?;
        AllowanceService::new(self.database).trash(
            resource_id,
            allowance_id,
            reason.as_deref().unwrap_or_default(),
        )
    }

    pub fn restore_allowance(
        &self,
        resource_id: &str,
        allowance_id: &str,
    ) -> Result<AllowanceSummary, AppError> {
        AllowanceService::new(self.database).restore(resource_id, allowance_id)
    }

    pub fn trash(&self) -> Result<Vec<TrashEntrySummary>, AppError> {
        let now = OffsetDateTime::now_utc();
        let archived_resources = self.resources.list_archived()?;
        let archived_resource_ids: HashSet<&str> = archived_resources
            .iter()
            .map(|resource| resource.id.as_str())
            .collect();
        let mut entries = Vec::new();
        for resource in &archived_resources {
            let Some(archived_at) = resource.archived_at.as_deref() else {
                continue;
            };
            let (purge_after, purge_eligible) = retention_window(archived_at, now)?;
            let allocations = self.allocations.count_for_resource(&resource.id)?;
            entries.push(TrashEntrySummary {
                kind: TrashEntryKind::Resource,
                id: resource.id.clone(),
                resource_id: resource.id.clone(),
                resource_name: resource.name.clone(),
                label: resource.name.clone(),
                trashed_at: archived_at.to_owned(),
                purge_after,
                purge_eligible,
                blocked_reason: allocation_purge_guard(allocations).map(str::to_owned),
            });
        }
        for account in self.accounts.list_archived()? {
            if archived_resource_ids.contains(account.resource_id.as_str()) {
                continue;
            }
            let Some(resource) = self.resources.get(&account.resource_id)? else {
                continue;
            };
            let Some(archived_at) = account.archived_at.as_deref() else {
                continue;
            };
            let (purge_after, purge_eligible) = retention_window(archived_at, now)?;
            entries.push(TrashEntrySummary {
                kind: TrashEntryKind::Account,
                id: account.id.clone(),
                resource_id: account.resource_id.clone(),
                resource_name: resource.name,
                label: account.label.clone(),
                trashed_at: archived_at.to_owned(),
                purge_after,
                purge_eligible,
                blocked_reason: None,
            });
        }
        for allowance in self.allowances.list_trashed()? {
            if archived_resource_ids.contains(allowance.resource_id.as_str()) {
                continue;
            }
            let Some(resource) = self.resources.get(&allowance.resource_id)? else {
                continue;
            };
            let Some(trashed_at) = allowance.trashed_at.as_deref() else {
                continue;
            };
            let (purge_after, purge_eligible) = retention_window(trashed_at, now)?;
            entries.push(TrashEntrySummary {
                kind: TrashEntryKind::Allowance,
                id: allowance.id.clone(),
                resource_id: allowance.resource_id.clone(),
                resource_name: resource.name,
                label: allowance.name.clone(),
                trashed_at: trashed_at.to_owned(),
                purge_after,
                purge_eligible,
                blocked_reason: None,
            });
        }
        entries.sort_by(|left, right| {
            left.trashed_at
                .cmp(&right.trashed_at)
                .then(left.kind.rank().cmp(&right.kind.rank()))
                .then_with(|| left.label.to_lowercase().cmp(&right.label.to_lowercase()))
                .then(left.id.cmp(&right.id))
        });
        Ok(entries)
    }

    pub fn purge_resource(
        &self,
        resource_id: &str,
        confirmed: bool,
    ) -> Result<PurgeResult, AppError> {
        let _operation = self.database.try_lock_docs_filesystem_operation()?;
        ensure_confirmed(confirmed)?;
        let current = self.resource_record(resource_id)?;
        if current.ownership_status != OwnershipStatus::Archived.as_str() {
            return Err(invalid_lifecycle(
                "only an archived resource can be permanently deleted",
            ));
        }
        let archived_at = current
            .archived_at
            .as_deref()
            .ok_or_else(|| invalid_lifecycle("the archive timestamp is missing"))?;
        ensure_retention_elapsed(archived_at)?;
        let allocations = self.allocations.count_for_resource(resource_id)?;
        if let Some(reason) = allocation_purge_guard(allocations) {
            return Err(invalid_lifecycle(reason));
        }
        let attachments = ResourceAttachmentService::new(self.database);
        let inventory = attachments.resource_purge_inventory(resource_id)?;
        let keys = self.api_keys.list_for_resource(resource_id)?;
        self.delete_credentials(&keys)?;
        attachments.delete_scope_files(&inventory)?;
        let counts = self
            .resources
            .purge_with_counts(resource_id)?
            .ok_or_else(|| invalid_lifecycle("the archived resource could not be deleted"))?;
        Ok(PurgeResult {
            kind: TrashEntryKind::Resource,
            id: current.id.clone(),
            resource_id: current.id,
            label: current.name,
            external_locations: inventory.external_locations,
            counts: PurgeCounts {
                credentials: keys.len() as u64,
                accounts: counts.accounts,
                allowances: counts.allowances,
                usage_records: counts.usage_records,
                models: counts.models,
                allocations: counts.allocations,
                references: counts.references,
                history_events: counts.history_events,
                launch_actions: counts.launch_actions,
                attachments: counts.attachments,
                attachment_revisions: counts.attachment_revisions,
                attachment_trash: counts.attachment_trash,
                attachment_pending_exports: counts.attachment_pending_exports,
                attachment_external_exports: counts.attachment_completed_exports,
            },
        })
    }

    pub fn purge_account(
        &self,
        resource_id: &str,
        account_id: &str,
        confirmed: bool,
    ) -> Result<PurgeResult, AppError> {
        let _operation = self.database.try_lock_docs_filesystem_operation()?;
        ensure_confirmed(confirmed)?;
        let account = self.account_record(resource_id, account_id)?;
        if account.account_status != AccountStatus::Archived.as_str() {
            return Err(invalid_lifecycle(
                "only an archived account can be permanently deleted",
            ));
        }
        self.ensure_parent_resource_active(resource_id)?;
        let archived_at = account
            .archived_at
            .as_deref()
            .ok_or_else(|| invalid_lifecycle("the archive timestamp is missing"))?;
        ensure_retention_elapsed(archived_at)?;
        let attachments = ResourceAttachmentService::new(self.database);
        let inventory = attachments.account_purge_inventory(resource_id, account_id)?;
        let keys = self.api_keys.list_for_account(resource_id, account_id)?;
        self.delete_credentials(&keys)?;
        attachments.delete_scope_files(&inventory)?;
        let counts = self
            .accounts
            .purge_with_counts(resource_id, account_id)?
            .ok_or_else(|| invalid_lifecycle("the archived account could not be deleted"))?;
        Ok(PurgeResult {
            kind: TrashEntryKind::Account,
            id: account.id.clone(),
            resource_id: account.resource_id.clone(),
            label: account.label.clone(),
            external_locations: inventory.external_locations,
            counts: PurgeCounts {
                credentials: keys.len() as u64,
                accounts: 1,
                allowances: counts.allowances,
                usage_records: counts.usage_records,
                attachments: counts.attachments,
                attachment_revisions: counts.attachment_revisions,
                attachment_trash: counts.attachment_trash,
                attachment_pending_exports: counts.attachment_pending_exports,
                attachment_external_exports: counts.attachment_completed_exports,
                ..PurgeCounts::default()
            },
        })
    }

    pub fn purge_allowance(
        &self,
        resource_id: &str,
        allowance_id: &str,
        confirmed: bool,
    ) -> Result<PurgeResult, AppError> {
        ensure_confirmed(confirmed)?;
        let allowance = self.allowance_record(resource_id, allowance_id)?;
        let trashed_at = allowance.trashed_at.as_deref().ok_or_else(|| {
            invalid_lifecycle("only a trashed allowance can be permanently deleted")
        })?;
        self.ensure_parent_resource_active(resource_id)?;
        ensure_retention_elapsed(trashed_at)?;
        if self.allowances.count_overrides(resource_id, allowance_id)? > 0 {
            return Err(invalid_lifecycle(
                "resolve dependent overrides before permanently deleting this allowance",
            ));
        }
        let counts = self
            .allowances
            .purge_with_counts(resource_id, allowance_id)?
            .ok_or_else(|| invalid_lifecycle("the trashed allowance could not be deleted"))?;
        Ok(PurgeResult {
            kind: TrashEntryKind::Allowance,
            id: allowance.id.clone(),
            resource_id: allowance.resource_id.clone(),
            label: allowance.name.clone(),
            external_locations: Vec::new(),
            counts: PurgeCounts {
                allowances: 1,
                usage_records: counts.usage_records,
                ..PurgeCounts::default()
            },
        })
    }

    fn resource_record(&self, resource_id: &str) -> Result<ResourceRecord, AppError> {
        self.resources
            .get(resource_id)?
            .ok_or_else(|| invalid_lifecycle("resource does not exist"))
    }

    fn resource_summary(&self, resource_id: &str) -> Result<ResourceSummary, AppError> {
        Ok(ResourceService::new(self.database)
            .get(resource_id)?
            .resource)
    }

    fn account_record(
        &self,
        resource_id: &str,
        account_id: &str,
    ) -> Result<ResourceAccountRecord, AppError> {
        self.accounts
            .get(resource_id, account_id)?
            .ok_or_else(|| invalid_lifecycle("account does not exist"))
    }

    fn allowance_record(
        &self,
        resource_id: &str,
        allowance_id: &str,
    ) -> Result<crate::db::allowances::AllowanceRecord, AppError> {
        self.allowances
            .get(resource_id, allowance_id)?
            .ok_or_else(|| invalid_lifecycle("allowance does not exist"))
    }

    fn ensure_parent_resource_active(&self, resource_id: &str) -> Result<(), AppError> {
        let resource = self.resource_record(resource_id)?;
        if resource.ownership_status == OwnershipStatus::Archived.as_str() {
            return Err(invalid_lifecycle(
                "restore the archived resource before deleting one of its records individually",
            ));
        }
        Ok(())
    }

    fn delete_credentials(&self, keys: &[ApiKeyRecord]) -> Result<(), AppError> {
        for key in keys {
            let reference = CredentialReference::parse_production(&key.credential_reference)?;
            self.credentials.delete(&reference)?;
        }
        Ok(())
    }
}

pub(crate) fn restore_ownership(record: &ResourceRecord) -> OwnershipStatus {
    record
        .status_before_archive
        .as_deref()
        .and_then(OwnershipStatus::parse)
        .filter(|status| *status != OwnershipStatus::Archived)
        .unwrap_or_else(|| {
            if record.claimed_at.is_some() {
                OwnershipStatus::Owned
            } else {
                OwnershipStatus::Potential
            }
        })
}

pub(crate) fn allocation_purge_guard(allocation_count: usize) -> Option<&'static str> {
    (allocation_count > 0).then_some("remove project allocations before permanent deletion")
}

pub(crate) fn retention_window(
    trashed_at: &str,
    now: OffsetDateTime,
) -> Result<(String, bool), AppError> {
    let parsed =
        OffsetDateTime::parse(trashed_at, &Rfc3339).map_err(|_| invalid_lifecycle_stored())?;
    let purge_after = parsed + Duration::days(TRASH_RETENTION_DAYS);
    let formatted = purge_after
        .format(&Rfc3339)
        .map_err(|_| invalid_lifecycle_stored())?;
    Ok((formatted, purge_after <= now))
}

fn ensure_retention_elapsed(trashed_at: &str) -> Result<(), AppError> {
    let (_, eligible) = retention_window(trashed_at, OffsetDateTime::now_utc())?;
    if !eligible {
        return Err(invalid_lifecycle(
            "the 30-day Trash recovery window has not elapsed",
        ));
    }
    Ok(())
}

fn ensure_confirmed(confirmed: bool) -> Result<(), AppError> {
    if !confirmed {
        return Err(invalid_lifecycle(
            "permanent deletion requires explicit confirmation",
        ));
    }
    Ok(())
}

fn validate_reason(reason: Option<&str>) -> Result<Option<String>, AppError> {
    let Some(reason) = reason else {
        return Ok(None);
    };
    let reason = reason.trim();
    if reason.is_empty() {
        return Ok(None);
    }
    if reason.len() > MAX_ARCHIVE_REASON_LENGTH || reason.chars().any(char::is_control) {
        return Err(invalid_lifecycle("archive or trash reason is invalid"));
    }
    Ok(Some(reason.to_owned()))
}

fn invalid_lifecycle(message: impl Into<String>) -> AppError {
    AppError::new(AppErrorCode::InvalidResource, message)
}

fn invalid_lifecycle_stored() -> AppError {
    AppError::new(
        AppErrorCode::InvalidResource,
        "stored resource lifecycle data is invalid",
    )
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::{
        allocation_purge_guard, ensure_confirmed, restore_ownership, retention_window,
        OwnershipStatus, ResourceRecord,
    };

    fn resource_record(
        ownership_status: &str,
        claimed_at: Option<&str>,
        status_before_archive: Option<&str>,
    ) -> ResourceRecord {
        ResourceRecord {
            id: "11111111-1111-4111-8111-111111111111".to_owned(),
            name: "Resource".to_owned(),
            description: String::new(),
            category: "ai_coding".to_owned(),
            ownership_status: ownership_status.to_owned(),
            product_info: String::new(),
            source_url: None,
            claimed_at: claimed_at.map(str::to_owned),
            archived_at: Some("2026-11-01T00:00:00Z".to_owned()),
            archive_reason: None,
            status_before_archive: status_before_archive.map(str::to_owned),
            created_at: "2026-10-01T00:00:00Z".to_owned(),
            updated_at: "2026-11-01T00:00:00Z".to_owned(),
        }
    }

    #[test]
    fn restore_ownership_uses_the_stored_prior_status_then_a_valid_fallback() {
        assert_eq!(
            restore_ownership(&resource_record("archived", None, Some("owned"))),
            OwnershipStatus::Owned
        );
        assert_eq!(
            restore_ownership(&resource_record("archived", None, Some("potential"))),
            OwnershipStatus::Potential
        );
        assert_eq!(
            restore_ownership(&resource_record(
                "archived",
                Some("2026-10-02T00:00:00Z"),
                None
            )),
            OwnershipStatus::Owned
        );
        for invalid in [None, Some("archived"), Some("leased")] {
            assert_eq!(
                restore_ownership(&resource_record("archived", None, invalid)),
                OwnershipStatus::Potential
            );
        }
    }

    #[test]
    fn retention_window_is_exactly_thirty_days_and_never_deletes_on_its_own() {
        let now = datetime!(2026-12-04 12:00:00 UTC);
        let (purge_after, eligible) =
            retention_window("2026-11-05T12:00:00Z", now).expect("window");
        assert!(!eligible);
        assert_eq!(purge_after, "2026-12-05T12:00:00Z");

        let (_, eligible) = retention_window("2026-11-04T12:00:00Z", now).expect("window");
        assert!(eligible);

        // A timestamp beyond the window does nothing until a purge is requested.
        let (_, eligible) = retention_window("2026-01-01T00:00:00Z", now).expect("window");
        assert!(eligible);
        assert!(retention_window("not-a-timestamp", now).is_err());
    }

    #[test]
    fn a_project_allocation_blocks_purge_and_confirmation_is_required() {
        assert!(allocation_purge_guard(0).is_none());
        assert!(allocation_purge_guard(1).is_some());
        assert!(ensure_confirmed(true).is_ok());
        let error = ensure_confirmed(false).expect_err("confirmation required");
        assert_eq!(error.code, crate::error::AppErrorCode::InvalidResource);
        assert!(!error.message.contains("11111111"));
    }
}
