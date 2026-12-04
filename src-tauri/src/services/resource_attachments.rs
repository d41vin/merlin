use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::Serialize;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::db::attachments::{
    AttachmentOwnerReferenceRecord, AttachmentRecord, AttachmentRevisionRecord,
    AttachmentTrashRecord, DocsAttachmentsRepository,
};
use crate::db::resource_accounts::{ResourceAccountRecord, ResourceAccountsRepository};
use crate::db::resources::{validate_resource_id, ResourceRecord, ResourcesRepository};
use crate::db::{utc_timestamp, AppDatabase};
use crate::error::{AppError, AppErrorCode};
use crate::filesystem::hash::{sha256_bytes, sha256_file};
use crate::filesystem::{atomic, confined};
use crate::security::attachment_envelope::{decrypt_attachment_bytes, encrypt_attachment_bytes};
use crate::security::secret_detection::{describe_findings, detect_secrets, SecretFinding};
use crate::services::docs_attachments::{
    attachment_error, categories_of, categories_option, display_name_from_path,
    ensure_not_quarantined, media_type_for_name, preview_kind, read_source_file,
    resolve_export_directory, sensitive_error, unique_export_path, validate_display_name,
    write_new_managed_file, AttachmentPreviewKind, AttachmentQuarantineState, MAX_ATTACHMENT_BYTES,
    MAX_ATTACHMENT_PREVIEW_BYTES, PRIVATE_ENCRYPTION_FORMAT, PRIVATE_PAYLOAD_CONTEXT_PREFIX,
};
use crate::services::resource_lifecycle::retention_window;

const RESOURCE_STORE_DIRECTORY: &str = "resource-store";
const ATTACHMENTS_DIRECTORY: &str = "attachments";
const REVISIONS_DIRECTORY: &str = "revisions";
const REVISION_CONTEXT_PREFIX: &str = "attachment-revision:v1:";
const EXPORT_STAGING_PREFIX: &str = ".merlin-export-";
const EXPORT_STAGING_SUFFIX: &str = ".part";
pub const MAX_ATTACHMENT_REVISIONS: usize = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceAttachmentOwnerType {
    Resource,
    Account,
}

impl ResourceAttachmentOwnerType {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "resource" => Some(Self::Resource),
            "account" => Some(Self::Account),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Resource => "resource",
            Self::Account => "account",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceAttachmentState {
    Available,
    Missing,
    Removed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceAttachmentReferenceSummary {
    pub owner_type: ResourceAttachmentOwnerType,
    pub owner_id: String,
    pub label: String,
    pub is_origin: bool,
    pub removable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceAttachmentSummary {
    pub id: String,
    pub display_name: String,
    pub content_hash: String,
    pub size_bytes: u64,
    pub media_type: String,
    pub state: ResourceAttachmentState,
    pub encrypted: bool,
    pub preview_kind: AttachmentPreviewKind,
    pub previewable: bool,
    pub quarantine_state: AttachmentQuarantineState,
    pub quarantined_at: Option<String>,
    pub purged_at: Option<String>,
    pub created_at: String,
    pub origin_label: String,
    pub owned_here: bool,
    pub reference_count: usize,
    pub references: Vec<ResourceAttachmentReferenceSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceAttachmentShareCandidate {
    pub id: String,
    pub display_name: String,
    pub size_bytes: u64,
    pub media_type: String,
    pub preview_kind: AttachmentPreviewKind,
    pub origin_label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum ResourceAttachmentImportOutcome {
    Imported {
        attachment: ResourceAttachmentSummary,
        deduplicated: bool,
    },
    Refused {
        findings: Vec<SecretFinding>,
        reasons: Vec<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceAttachmentQuarantineResult {
    pub attachment: ResourceAttachmentSummary,
    pub findings: Vec<SecretFinding>,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceAttachmentReferenceResult {
    pub attachment_id: String,
    pub changed: bool,
    pub reference_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceAttachmentExportResult {
    pub attachment_id: String,
    pub export_path: String,
    pub content_hash: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceAttachmentPurgeResult {
    pub attachment_id: String,
    pub display_name: String,
    pub affected_attachments: usize,
    pub payload_removed: bool,
    pub derivatives_removed: usize,
    pub revisions_removed: usize,
    pub trash_entries_removed: usize,
    pub pending_exports_removed: usize,
    pub external_locations: Vec<String>,
    pub secure_deletion_limited: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceAttachmentRevisionSummary {
    pub id: String,
    pub content_hash: String,
    pub size_bytes: u64,
    pub media_type: String,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceAttachmentTrashSummary {
    pub id: String,
    pub attachment_id: String,
    pub display_name: String,
    pub size_bytes: u64,
    pub media_type: String,
    pub owner_label: String,
    pub trashed_at: String,
    pub purge_after: String,
    pub purge_eligible: bool,
    pub restore_eligible: bool,
    pub revision_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceAttachmentTrashResult {
    pub attachment_id: String,
    pub trash_id: String,
    pub trashed_at: String,
    pub purge_after: String,
    pub revisions_retained: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum ResourceAttachmentReplaceOutcome {
    Replaced {
        attachment: ResourceAttachmentSummary,
        revision_created: bool,
    },
    Refused {
        findings: Vec<SecretFinding>,
        reasons: Vec<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceAttachmentTrashRestoreResult {
    pub attachment: ResourceAttachmentSummary,
    pub trash_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceAttachmentRevisionRestoreResult {
    pub attachment: ResourceAttachmentSummary,
    pub restored_revision_id: String,
    pub revision_created: bool,
}

/// Non-secret inventory used before a resource/account purge deletes managed files.
#[derive(Debug, Clone, Default)]
pub(crate) struct AttachmentScopePurge {
    pub(crate) resource_id: String,
    pub(crate) revisions: u64,
    pub(crate) trash_entries: u64,
    pub(crate) pending_exports: u64,
    pub(crate) completed_exports: u64,
    pub(crate) external_locations: Vec<String>,
    payload_references: Vec<String>,
    revision_references: Vec<String>,
    derivative_references: Vec<String>,
    pending_staging_paths: Vec<String>,
}

#[derive(Debug, Default)]
struct AttachmentFileInventory {
    revision_references: Vec<String>,
    derivative_references: Vec<String>,
    pending_staging_paths: Vec<String>,
    completed_locations: Vec<String>,
    revisions: u64,
    pending_exports: u64,
    completed_exports: u64,
}

struct RecordedRevision {
    created: bool,
    id: String,
    storage_reference: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceAttachmentContent {
    pub media_type: String,
    pub preview_kind: AttachmentPreviewKind,
    pub bytes: Vec<u8>,
}

pub struct ResourceAttachmentService<'a> {
    database: &'a AppDatabase,
    resources: ResourcesRepository<'a>,
    accounts: ResourceAccountsRepository<'a>,
    attachments: DocsAttachmentsRepository<'a>,
}

impl<'a> ResourceAttachmentService<'a> {
    pub fn new(database: &'a AppDatabase) -> Self {
        Self {
            database,
            resources: ResourcesRepository::new(database),
            accounts: ResourceAccountsRepository::new(database),
            attachments: DocsAttachmentsRepository::new(database),
        }
    }

    pub fn list(
        &self,
        resource_id: &str,
        account_id: Option<&str>,
    ) -> Result<Vec<ResourceAttachmentSummary>, AppError> {
        let owner = self.resolve_owner(resource_id, account_id)?;
        self.attachments
            .list(owner.kind.as_str(), &owner.id)?
            .iter()
            .map(|record| self.summary(&owner, record))
            .collect()
    }

    pub fn share_candidates(
        &self,
        resource_id: &str,
        account_id: Option<&str>,
    ) -> Result<Vec<ResourceAttachmentShareCandidate>, AppError> {
        let owner = self.resolve_owner(resource_id, account_id)?;
        let mut candidates = Vec::new();
        for record in self
            .attachments
            .list_share_candidates(owner.kind.as_str(), &owner.id)?
        {
            if self.origin_resource_id(&record).is_err() {
                continue;
            }
            candidates.push(ResourceAttachmentShareCandidate {
                id: record.id.clone(),
                display_name: record.display_name.clone(),
                size_bytes: u64::try_from(record.size_bytes).unwrap_or(u64::MAX),
                media_type: record.media_type.clone(),
                preview_kind: preview_kind(&record.media_type),
                origin_label: self.owner_label(&record.owner_type, &record.owner_id),
            });
        }
        Ok(candidates)
    }

    pub fn import(
        &self,
        resource_id: &str,
        account_id: Option<&str>,
        source_path: &str,
        display_name: Option<&str>,
        redaction_confirmed: bool,
    ) -> Result<ResourceAttachmentImportOutcome, AppError> {
        let _operation = self.database.try_lock_docs_filesystem_operation()?;
        let owner = self.resolve_owner(resource_id, account_id)?;
        self.ensure_mutable(&owner)?;
        if !redaction_confirmed {
            return Err(sensitive_error(
                "confirm that secrets were redacted before importing this attachment",
            ));
        }
        let bytes = read_source_file(source_path)?;
        let findings = detect_secrets(&bytes);
        if !findings.is_empty() {
            self.attachments.insert_security_event(
                &Uuid::new_v4().to_string(),
                owner.kind.as_str(),
                &owner.id,
                None,
                "import_refused",
                Some(&categories_of(&findings)),
                Some("import_refused"),
                &utc_timestamp()?,
            )?;
            return Ok(ResourceAttachmentImportOutcome::Refused {
                reasons: describe_findings(&findings),
                findings,
            });
        }
        let content_hash = sha256_bytes(&bytes);
        let media_type = media_type_for_name(source_path);
        let name = display_name
            .map(validate_display_name)
            .transpose()?
            .unwrap_or_else(|| display_name_from_path(source_path));
        let size_bytes = i64::try_from(bytes.len()).unwrap_or(i64::MAX);

        if let Some(existing) = self.attachments.find_available_private_by_hash(
            owner.kind.as_str(),
            &owner.id,
            &content_hash,
        )? {
            if self
                .read_private_payload(&existing)
                .map(|value| sha256_bytes(&value) == content_hash)
                .unwrap_or(false)
            {
                let storage_reference = existing.storage_reference.clone();
                let encryption_context = existing.encryption_context.clone();
                let id = Uuid::new_v4().to_string();
                let timestamp = utc_timestamp()?;
                self.attachments.insert(
                    &id,
                    owner.kind.as_str(),
                    &owner.id,
                    "private",
                    &name,
                    &storage_reference,
                    &content_hash,
                    size_bytes,
                    media_type,
                    Some(PRIVATE_ENCRYPTION_FORMAT),
                    encryption_context.as_deref(),
                    &timestamp,
                )?;
                let record = self.attachment_by_id(&id)?;
                return Ok(ResourceAttachmentImportOutcome::Imported {
                    attachment: self.summary(&owner, &record)?,
                    deduplicated: true,
                });
            }
        }

        let payload_id = Uuid::new_v4().to_string();
        let storage_reference = format!("{ATTACHMENTS_DIRECTORY}/{payload_id}.mlatt");
        let encryption_context = format!("{PRIVATE_PAYLOAD_CONTEXT_PREFIX}{payload_id}");
        let envelope = encrypt_attachment_bytes(&bytes, &encryption_context)?;
        let destination = self.managed_destination(&owner.resource_id, &storage_reference)?;
        write_new_managed_file(&destination, &envelope)?;
        if decrypt_attachment_bytes(&envelope, &encryption_context)
            .map(|value| sha256_bytes(&value) != content_hash)
            .unwrap_or(true)
        {
            let _ = std::fs::remove_file(&destination);
            return Err(attachment_error(
                "the encrypted attachment copy did not verify; nothing was imported",
            ));
        }

        let id = Uuid::new_v4().to_string();
        let timestamp = utc_timestamp()?;
        if let Err(error) = self.attachments.insert(
            &id,
            owner.kind.as_str(),
            &owner.id,
            "private",
            &name,
            &storage_reference,
            &content_hash,
            size_bytes,
            media_type,
            Some(PRIVATE_ENCRYPTION_FORMAT),
            Some(&encryption_context),
            &timestamp,
        ) {
            let _ = std::fs::remove_file(&destination);
            return Err(error);
        }
        let record = self.attachment_by_id(&id)?;
        Ok(ResourceAttachmentImportOutcome::Imported {
            attachment: self.summary(&owner, &record)?,
            deduplicated: false,
        })
    }

    pub fn add_reference(
        &self,
        resource_id: &str,
        account_id: Option<&str>,
        attachment_id: &str,
    ) -> Result<ResourceAttachmentReferenceResult, AppError> {
        let owner = self.resolve_owner(resource_id, account_id)?;
        self.ensure_mutable(&owner)?;
        let record = self.attachment_by_id(attachment_id)?;
        if record.owner_type == "project" {
            return Err(attachment_error(
                "project document attachments cannot be shared with resources",
            ));
        }
        ensure_available(&record)?;
        ensure_not_quarantined(&record)?;
        let changed = if self.owner_has_reference(&owner, &record)? {
            false
        } else {
            self.attachments.insert_owner_reference(
                &Uuid::new_v4().to_string(),
                &record.id,
                owner.kind.as_str(),
                &owner.id,
                &utc_timestamp()?,
            )?
        };
        Ok(ResourceAttachmentReferenceResult {
            attachment_id: record.id.clone(),
            changed,
            reference_count: self.reference_count(&record.id)?,
        })
    }

    pub fn remove_reference(
        &self,
        resource_id: &str,
        account_id: Option<&str>,
        attachment_id: &str,
    ) -> Result<ResourceAttachmentReferenceResult, AppError> {
        let owner = self.resolve_owner(resource_id, account_id)?;
        self.ensure_mutable(&owner)?;
        let record = self.attachment_by_id(attachment_id)?;
        if !self.owner_has_reference(&owner, &record)? {
            return Err(attachment_error(
                "this record does not reference the attachment",
            ));
        }
        let reference_count = self.reference_count(&record.id)?;
        if reference_count <= 1 {
            return Err(attachment_error(
                "the last reference cannot be removed until attachment removal is available",
            ));
        }
        let removed =
            self.attachments
                .delete_owner_reference(&record.id, owner.kind.as_str(), &owner.id)?;
        Ok(ResourceAttachmentReferenceResult {
            attachment_id: record.id.clone(),
            changed: removed,
            reference_count: self.reference_count(&record.id)?,
        })
    }

    pub fn read(
        &self,
        resource_id: &str,
        account_id: Option<&str>,
        attachment_id: &str,
    ) -> Result<ResourceAttachmentContent, AppError> {
        let owner = self.resolve_owner(resource_id, account_id)?;
        let record = self.accessible_attachment(&owner, attachment_id)?;
        ensure_available(&record)?;
        ensure_not_quarantined(&record)?;
        let preview = preview_kind(&record.media_type);
        if preview == AttachmentPreviewKind::Unsupported {
            return Err(attachment_error(
                "this attachment type cannot be previewed safely in Merlin",
            ));
        }
        if u64::try_from(record.size_bytes).unwrap_or(u64::MAX) > MAX_ATTACHMENT_PREVIEW_BYTES {
            return Err(attachment_error(
                "the attachment is too large for the in-app preview",
            ));
        }
        let bytes = self.verified_bytes(&record)?;
        Ok(ResourceAttachmentContent {
            media_type: record.media_type,
            preview_kind: preview,
            bytes,
        })
    }

    pub fn export(
        &self,
        resource_id: &str,
        account_id: Option<&str>,
        attachment_id: &str,
        destination_directory: &str,
    ) -> Result<ResourceAttachmentExportResult, AppError> {
        let _operation = self.database.try_lock_docs_filesystem_operation()?;
        let owner = self.resolve_owner(resource_id, account_id)?;
        let record = self.accessible_attachment(&owner, attachment_id)?;
        ensure_available(&record)?;
        ensure_not_quarantined(&record)?;
        let bytes = self.verified_bytes(&record)?;
        let destination = resolve_export_directory(destination_directory)?;
        let export_path = unique_export_path(&destination, &record.display_name)?;
        let staging_path = destination.join(format!(
            "{EXPORT_STAGING_PREFIX}{}{EXPORT_STAGING_SUFFIX}",
            Uuid::new_v4()
        ));
        let export_id = Uuid::new_v4().to_string();
        let expected = sha256_bytes(&bytes);
        let timestamp = utc_timestamp()?;
        self.attachments.insert_pending_export(
            &export_id,
            &record.id,
            &staging_path.to_string_lossy(),
            &export_path.to_string_lossy(),
            &expected,
            &timestamp,
        )?;
        if let Err(error) = write_export_staging(&staging_path, &bytes) {
            let _ = std::fs::remove_file(&staging_path);
            let _ = self.attachments.delete_export(&export_id);
            return Err(error);
        }
        if let Err(error) = atomic::publish_new_file(&staging_path, &export_path) {
            let _ = std::fs::remove_file(&staging_path);
            let _ = self.attachments.delete_export(&export_id);
            return Err(error);
        }
        let actual = match sha256_file(&export_path) {
            Ok(actual) => actual,
            Err(error) => {
                let _ = std::fs::remove_file(&export_path);
                let _ = self.attachments.delete_export(&export_id);
                return Err(error);
            }
        };
        if actual != expected {
            let _ = std::fs::remove_file(&export_path);
            let _ = self.attachments.delete_export(&export_id);
            return Err(AppError::new(
                AppErrorCode::RecoveryRequired,
                "the exported attachment did not verify; the managed copy was retained",
            ));
        }
        let completion = self
            .attachments
            .complete_export(&export_id, &utc_timestamp()?);
        let completed = match completion {
            Ok(completed) => completed,
            Err(error) => {
                let _ = std::fs::remove_file(&export_path);
                let _ = self.attachments.delete_export(&export_id);
                return Err(error);
            }
        };
        if !completed {
            let _ = std::fs::remove_file(&export_path);
            let _ = self.attachments.delete_export(&export_id);
            return Err(AppError::new(
                AppErrorCode::RecoveryRequired,
                "the export could not be recorded, so the new plaintext copy was removed",
            ));
        }
        Ok(ResourceAttachmentExportResult {
            attachment_id: record.id,
            export_path: export_path.to_string_lossy().into_owned(),
            content_hash: expected,
            size_bytes: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
        })
    }

    pub fn quarantine(
        &self,
        resource_id: &str,
        account_id: Option<&str>,
        attachment_id: &str,
    ) -> Result<ResourceAttachmentQuarantineResult, AppError> {
        let owner = self.resolve_owner(resource_id, account_id)?;
        let record = self.accessible_attachment(&owner, attachment_id)?;
        ensure_available(&record)?;
        let findings = self.detect_attachment(&record);
        if record.quarantine_state != "quarantined" {
            let timestamp = utc_timestamp()?;
            self.attachments.set_quarantined(&record.id, &timestamp)?;
            self.attachments.insert_security_event(
                &Uuid::new_v4().to_string(),
                &record.owner_type,
                &record.owner_id,
                Some(&record.id),
                "quarantined",
                categories_option(&findings).as_deref(),
                Some("user_reported"),
                &timestamp,
            )?;
        }
        let record = self.attachment_by_id(&record.id)?;
        Ok(ResourceAttachmentQuarantineResult {
            attachment: self.summary(&owner, &record)?,
            reasons: describe_findings(&findings),
            findings,
        })
    }

    pub fn purge(
        &self,
        resource_id: &str,
        account_id: Option<&str>,
        attachment_id: &str,
    ) -> Result<ResourceAttachmentPurgeResult, AppError> {
        let _operation = self.database.try_lock_docs_filesystem_operation()?;
        let owner = self.resolve_owner(resource_id, account_id)?;
        let record = self.accessible_attachment(&owner, attachment_id)?;
        if record.quarantine_state != "quarantined" {
            return Err(sensitive_error(
                "quarantine the attachment before purging its managed copies",
            ));
        }
        ensure_available(&record)?;
        let findings = self.detect_attachment(&record);
        let timestamp = utc_timestamp()?;
        let storage_resource_id = self.origin_resource_id(&record)?;
        let inventory = self.purge_file_inventory(&storage_resource_id, &record)?;
        let payload_removed =
            self.remove_managed_file(&storage_resource_id, &record.storage_reference)?;
        let derivatives_removed = self.remove_inventory_files(&storage_resource_id, &inventory)?;
        let affected_attachments = self.attachments.finalize_purge(
            &record.owner_type,
            &record.owner_id,
            &record.storage_reference,
            &record.id,
            &Uuid::new_v4().to_string(),
            categories_option(&findings).as_deref(),
            Some("user_reported"),
            &timestamp,
        )?;
        if affected_attachments == 0 {
            return Err(attachment_error(
                "the attachment state changed before the purge committed",
            ));
        }
        Ok(ResourceAttachmentPurgeResult {
            attachment_id: record.id,
            display_name: record.display_name,
            affected_attachments,
            payload_removed,
            derivatives_removed,
            revisions_removed: usize::try_from(inventory.revisions).unwrap_or(usize::MAX),
            trash_entries_removed: 0,
            pending_exports_removed: usize::try_from(inventory.pending_exports)
                .unwrap_or(usize::MAX),
            external_locations: inventory.completed_locations,
            secure_deletion_limited: true,
        })
    }

    pub fn replace(
        &self,
        resource_id: &str,
        account_id: Option<&str>,
        attachment_id: &str,
        source_path: &str,
        redaction_confirmed: bool,
    ) -> Result<ResourceAttachmentReplaceOutcome, AppError> {
        let _operation = self.database.try_lock_docs_filesystem_operation()?;
        let owner = self.resolve_owner(resource_id, account_id)?;
        self.ensure_mutable(&owner)?;
        let record = self.accessible_attachment(&owner, attachment_id)?;
        ensure_available(&record)?;
        ensure_not_quarantined(&record)?;
        if !redaction_confirmed {
            return Err(sensitive_error(
                "confirm that secrets were redacted before replacing this attachment",
            ));
        }
        let bytes = read_source_file(source_path)?;
        let findings = detect_secrets(&bytes);
        if !findings.is_empty() {
            self.attachments.insert_security_event(
                &Uuid::new_v4().to_string(),
                owner.kind.as_str(),
                &owner.id,
                Some(&record.id),
                "import_refused",
                Some(&categories_of(&findings)),
                Some("replacement_refused"),
                &utc_timestamp()?,
            )?;
            return Ok(ResourceAttachmentReplaceOutcome::Refused {
                reasons: describe_findings(&findings),
                findings,
            });
        }
        let content_hash = sha256_bytes(&bytes);
        if content_hash == record.content_hash {
            return Err(attachment_error(
                "the replacement content is unchanged; no revision was created",
            ));
        }
        let media_type = media_type_for_name(source_path);
        let recorded =
            self.replace_active_payload(&owner, &record, &bytes, &content_hash, media_type)?;
        let record = self.attachment_by_id(&record.id)?;
        Ok(ResourceAttachmentReplaceOutcome::Replaced {
            attachment: self.summary(&owner, &record)?,
            revision_created: recorded.created,
        })
    }

    pub fn list_revisions(
        &self,
        resource_id: &str,
        account_id: Option<&str>,
        attachment_id: &str,
    ) -> Result<Vec<ResourceAttachmentRevisionSummary>, AppError> {
        let owner = self.resolve_owner(resource_id, account_id)?;
        let record = self.accessible_attachment(&owner, attachment_id)?;
        ensure_available(&record)?;
        self.attachments
            .list_revisions(&record.id)?
            .iter()
            .map(|revision| Ok(revision_summary(revision)))
            .collect()
    }

    pub fn restore_revision(
        &self,
        resource_id: &str,
        account_id: Option<&str>,
        attachment_id: &str,
        revision_id: &str,
    ) -> Result<ResourceAttachmentRevisionRestoreResult, AppError> {
        let _operation = self.database.try_lock_docs_filesystem_operation()?;
        let owner = self.resolve_owner(resource_id, account_id)?;
        self.ensure_mutable(&owner)?;
        let record = self.accessible_attachment(&owner, attachment_id)?;
        ensure_available(&record)?;
        ensure_not_quarantined(&record)?;
        let revision = self
            .attachments
            .get_revision(&record.id, revision_id)?
            .ok_or_else(|| attachment_error("the attachment revision does not exist"))?;
        let bytes = self.revision_bytes(&record, &revision)?;
        let content_hash = sha256_bytes(&bytes);
        if content_hash == record.content_hash {
            return Err(attachment_error(
                "the selected revision is already active; no revision was created",
            ));
        }
        let recorded = self.replace_active_payload(
            &owner,
            &record,
            &bytes,
            &content_hash,
            &revision.media_type,
        )?;
        self.remove_managed_file(
            &self.origin_resource_id(&record)?,
            &revision.storage_reference,
        )?;
        self.attachments.delete_revision(&revision.id)?;
        self.prune_revisions(&owner.resource_id, &record.id)?;
        let record = self.attachment_by_id(&record.id)?;
        Ok(ResourceAttachmentRevisionRestoreResult {
            attachment: self.summary(&owner, &record)?,
            restored_revision_id: revision.id,
            revision_created: recorded.created,
        })
    }

    pub fn trash(
        &self,
        resource_id: &str,
        account_id: Option<&str>,
        attachment_id: &str,
        confirmed: bool,
    ) -> Result<ResourceAttachmentTrashResult, AppError> {
        let _operation = self.database.try_lock_docs_filesystem_operation()?;
        let owner = self.resolve_owner(resource_id, account_id)?;
        self.ensure_mutable(&owner)?;
        let record = self.accessible_attachment(&owner, attachment_id)?;
        ensure_available(&record)?;
        ensure_not_quarantined(&record)?;
        if !confirmed {
            return Err(attachment_error(
                "moving an attachment to Trash requires explicit confirmation",
            ));
        }
        if record.owner_type != owner.kind.as_str() || record.owner_id != owner.id {
            return Err(attachment_error(
                "only the owning record can move an attachment to Trash",
            ));
        }
        let reference_count = self.reference_count(&record.id)?;
        if reference_count > 1 {
            return Err(attachment_error(
                "remove the other shared references before moving this attachment to Trash",
            ));
        }
        let storage_resource_id = self.origin_resource_id(&record)?;
        let timestamp = utc_timestamp()?;
        let (purge_after, _) = retention_window(&timestamp, OffsetDateTime::now_utc())?;
        let revisions_retained = self.attachments.list_revisions(&record.id)?.len();
        let trash = AttachmentTrashRecord {
            id: Uuid::new_v4().to_string(),
            attachment_id: record.id.clone(),
            resource_id: storage_resource_id,
            owner_type: record.owner_type.clone(),
            owner_id: record.owner_id.clone(),
            display_name: record.display_name.clone(),
            storage_reference: record.storage_reference.clone(),
            content_hash: record.content_hash.clone(),
            size_bytes: record.size_bytes,
            media_type: record.media_type.clone(),
            encryption_context: record
                .encryption_context
                .clone()
                .unwrap_or_else(|| format!("{PRIVATE_PAYLOAD_CONTEXT_PREFIX}{}", record.id)),
            trashed_at: timestamp.clone(),
        };
        self.attachments
            .insert_trash_and_remove_reference(&trash, &timestamp)?;
        Ok(ResourceAttachmentTrashResult {
            attachment_id: record.id,
            trash_id: trash.id,
            trashed_at: timestamp,
            purge_after,
            revisions_retained,
        })
    }

    pub fn list_trash(
        &self,
        resource_id: &str,
    ) -> Result<Vec<ResourceAttachmentTrashSummary>, AppError> {
        self.resource(resource_id)?;
        let now = OffsetDateTime::now_utc();
        let mut entries = Vec::new();
        for trash in self.attachments.list_trash_for_resource(resource_id)? {
            let (purge_after, purge_eligible) = retention_window(&trash.trashed_at, now)?;
            let quarantine = self
                .attachments
                .get_by_id(&trash.attachment_id)?
                .map(|record| record.quarantine_state == "quarantined")
                .unwrap_or(false);
            entries.push(ResourceAttachmentTrashSummary {
                id: trash.id.clone(),
                attachment_id: trash.attachment_id.clone(),
                display_name: trash.display_name.clone(),
                size_bytes: u64::try_from(trash.size_bytes).unwrap_or(u64::MAX),
                media_type: trash.media_type.clone(),
                owner_label: self.owner_label(&trash.owner_type, &trash.owner_id),
                trashed_at: trash.trashed_at.clone(),
                purge_after,
                purge_eligible,
                restore_eligible: !purge_eligible && !quarantine,
                revision_count: self.attachments.list_revisions(&trash.attachment_id)?.len(),
            });
        }
        Ok(entries)
    }

    pub fn restore_trash(
        &self,
        trash_id: &str,
    ) -> Result<ResourceAttachmentTrashRestoreResult, AppError> {
        let trash = self
            .attachments
            .get_trash(trash_id)?
            .ok_or_else(|| attachment_error("the Trash entry does not exist"))?;
        let record = self.attachment_by_id(&trash.attachment_id)?;
        if record.status != "removed" {
            return Err(attachment_error("the attachment is not in Trash"));
        }
        if record.quarantine_state == "quarantined" {
            return Err(sensitive_error(
                "a quarantined attachment cannot be restored; resolve the issue or purge it",
            ));
        }
        let (_, purge_eligible) = retention_window(&trash.trashed_at, OffsetDateTime::now_utc())?;
        if purge_eligible {
            return Err(attachment_error(
                "the 30-day Trash recovery window has elapsed; purge this entry explicitly",
            ));
        }
        let account_id = (trash.owner_type == "account").then_some(trash.owner_id.as_str());
        let owner = self.resolve_owner(&trash.resource_id, account_id)?;
        self.ensure_mutable(&owner)?;
        self.attachments.restore_trash_entry(
            &trash,
            &Uuid::new_v4().to_string(),
            &utc_timestamp()?,
        )?;
        let record = self.attachment_by_id(&trash.attachment_id)?;
        Ok(ResourceAttachmentTrashRestoreResult {
            attachment: self.summary(&owner, &record)?,
            trash_id: trash.id,
        })
    }

    pub fn purge_trash(
        &self,
        trash_id: &str,
        confirmed: bool,
    ) -> Result<ResourceAttachmentPurgeResult, AppError> {
        let _operation = self.database.try_lock_docs_filesystem_operation()?;
        if !confirmed {
            return Err(attachment_error(
                "permanent deletion requires explicit confirmation",
            ));
        }
        let trash = self
            .attachments
            .get_trash(trash_id)?
            .ok_or_else(|| attachment_error("the Trash entry does not exist"))?;
        let record = self.attachment_by_id(&trash.attachment_id)?;
        let (_, purge_eligible) = retention_window(&trash.trashed_at, OffsetDateTime::now_utc())?;
        if !purge_eligible {
            return Err(attachment_error(
                "the 30-day Trash recovery window has not elapsed",
            ));
        }
        let findings = self.detect_attachment(&record);
        let inventory = self.attachment_file_inventory(&trash.resource_id, &record)?;
        let payload_shared = self.attachments.count_available_by_storage_reference(
            &trash.owner_type,
            &trash.owner_id,
            &trash.storage_reference,
        )? > 0;
        let payload_removed = if payload_shared {
            false
        } else {
            self.remove_managed_file(&trash.resource_id, &record.storage_reference)?
        };
        let derivatives_removed = if payload_shared {
            for storage_reference in &inventory.revision_references {
                self.remove_managed_file(&trash.resource_id, storage_reference)?;
            }
            for staging_path in &inventory.pending_staging_paths {
                self.remove_pending_staging(staging_path)?;
            }
            0
        } else {
            self.remove_inventory_files(&trash.resource_id, &inventory)?
        };
        self.attachments.finalize_trash_purge(
            &trash.id,
            &record.id,
            &Uuid::new_v4().to_string(),
            &trash.owner_type,
            &trash.owner_id,
            categories_option(&findings).as_deref(),
            Some("trash_purged"),
            &utc_timestamp()?,
        )?;
        Ok(ResourceAttachmentPurgeResult {
            attachment_id: record.id,
            display_name: trash.display_name,
            affected_attachments: 1,
            payload_removed,
            derivatives_removed,
            revisions_removed: usize::try_from(inventory.revisions).unwrap_or(usize::MAX),
            trash_entries_removed: 1,
            pending_exports_removed: usize::try_from(inventory.pending_exports)
                .unwrap_or(usize::MAX),
            external_locations: inventory.completed_locations,
            secure_deletion_limited: true,
        })
    }

    /// Collects the managed attachment inventory for a resource purge. Shared references from
    /// records outside the purge tree block the purge instead of silently orphaning their payload.
    pub(crate) fn resource_purge_inventory(
        &self,
        resource_id: &str,
    ) -> Result<AttachmentScopePurge, AppError> {
        self.resource(resource_id)?;
        let records = self.attachments.list_owned_for_resource(resource_id)?;
        let mut owners = HashSet::new();
        owners.insert(("resource".to_owned(), resource_id.to_owned()));
        for account in self.accounts.list_for_resource(resource_id)? {
            owners.insert(("account".to_owned(), account.id));
        }
        self.collect_scope(resource_id, records, &owners)
    }

    pub(crate) fn account_purge_inventory(
        &self,
        resource_id: &str,
        account_id: &str,
    ) -> Result<AttachmentScopePurge, AppError> {
        let account = self
            .accounts
            .get(resource_id, account_id)?
            .ok_or_else(|| attachment_error("the account does not exist in this resource"))?;
        let records = self
            .attachments
            .list_owned_for_owner("account", account_id)?;
        let mut owners = HashSet::new();
        owners.insert(("account".to_owned(), account.id.clone()));
        self.collect_scope(&account.resource_id, records, &owners)
    }

    pub(crate) fn delete_scope_files(
        &self,
        inventory: &AttachmentScopePurge,
    ) -> Result<usize, AppError> {
        let mut derivatives_removed = 0;
        for storage_reference in &inventory.payload_references {
            self.remove_managed_file(&inventory.resource_id, storage_reference)?;
        }
        for storage_reference in &inventory.revision_references {
            self.remove_managed_file(&inventory.resource_id, storage_reference)?;
        }
        for storage_reference in &inventory.derivative_references {
            if self.remove_managed_file(&inventory.resource_id, storage_reference)? {
                derivatives_removed += 1;
            }
        }
        for staging_path in &inventory.pending_staging_paths {
            self.remove_pending_staging(staging_path)?;
        }
        Ok(derivatives_removed)
    }

    fn collect_scope(
        &self,
        resource_id: &str,
        records: Vec<AttachmentRecord>,
        owners: &HashSet<(String, String)>,
    ) -> Result<AttachmentScopePurge, AppError> {
        let mut inventory = AttachmentScopePurge {
            resource_id: resource_id.to_owned(),
            ..AttachmentScopePurge::default()
        };
        let mut payloads = HashSet::new();
        let mut revisions = HashSet::new();
        let mut derivatives = HashSet::new();
        let mut staging = HashSet::new();
        let mut external = HashSet::new();
        for record in &records {
            for reference in self.attachments.list_owner_references(&record.id)? {
                if !owners.contains(&(reference.owner_type.clone(), reference.owner_id.clone())) {
                    return Err(AppError::new(
                        AppErrorCode::InvalidResource,
                        "remove shared attachment references held by other records before permanent deletion",
                    ));
                }
            }
            if self
                .attachments
                .get_trash_for_attachment(&record.id)?
                .is_some()
            {
                inventory.trash_entries += 1;
            }
            payloads.insert(record.storage_reference.clone());
            let files = self.attachment_file_inventory(resource_id, record)?;
            inventory.revisions += files.revisions;
            inventory.pending_exports += files.pending_exports;
            inventory.completed_exports += files.completed_exports;
            revisions.extend(files.revision_references);
            derivatives.extend(files.derivative_references);
            staging.extend(files.pending_staging_paths);
            external.extend(files.completed_locations);
        }
        inventory.payload_references = payloads.into_iter().collect();
        inventory.revision_references = revisions.into_iter().collect();
        inventory.derivative_references = derivatives.into_iter().collect();
        inventory.pending_staging_paths = staging.into_iter().collect();
        inventory.external_locations = external.into_iter().collect();
        Ok(inventory)
    }

    fn replace_active_payload(
        &self,
        owner: &AttachmentOwnerContext,
        record: &AttachmentRecord,
        bytes: &[u8],
        content_hash: &str,
        media_type: &str,
    ) -> Result<RecordedRevision, AppError> {
        let recorded = self.record_active_revision(owner, record)?;
        let payload_id = Uuid::new_v4().to_string();
        let storage_reference = format!("{ATTACHMENTS_DIRECTORY}/{payload_id}.mlatt");
        let encryption_context = format!("{PRIVATE_PAYLOAD_CONTEXT_PREFIX}{payload_id}");
        let outcome = (|| -> Result<(), AppError> {
            let envelope = encrypt_attachment_bytes(bytes, &encryption_context)?;
            let destination = self.managed_destination(&owner.resource_id, &storage_reference)?;
            write_new_managed_file(&destination, &envelope)?;
            if decrypt_attachment_bytes(&envelope, &encryption_context)
                .map(|value| sha256_bytes(&value) != content_hash)
                .unwrap_or(true)
            {
                let _ = std::fs::remove_file(&destination);
                return Err(attachment_error(
                    "the encrypted replacement did not verify; the active attachment is unchanged",
                ));
            }
            if !self.attachments.replace_payload(
                &record.id,
                &storage_reference,
                content_hash,
                i64::try_from(bytes.len()).unwrap_or(i64::MAX),
                media_type,
                &encryption_context,
            )? {
                return Err(attachment_error(
                    "the attachment state changed before the replacement committed",
                ));
            }
            Ok(())
        })();
        if let Err(error) = outcome {
            let _ = self.remove_managed_file(&owner.resource_id, &storage_reference);
            if recorded.created {
                let _ = self.remove_managed_file(&owner.resource_id, &recorded.storage_reference);
                let _ = self.attachments.delete_revision(&recorded.id);
            }
            return Err(error);
        }
        // The previous active file is now represented by an encrypted revision copy. Remove it
        // unless another deduplicated attachment row still uses the same payload.
        if self.attachments.count_available_by_storage_reference(
            &record.owner_type,
            &record.owner_id,
            &record.storage_reference,
        )? == 0
        {
            let _ = self.remove_managed_file(&owner.resource_id, &record.storage_reference);
        }
        self.prune_revisions(&owner.resource_id, &record.id)?;
        Ok(recorded)
    }

    fn record_active_revision(
        &self,
        owner: &AttachmentOwnerContext,
        record: &AttachmentRecord,
    ) -> Result<RecordedRevision, AppError> {
        let timestamp = utc_timestamp()?;
        if let Some(existing) = self
            .attachments
            .find_revision_by_hash(&record.id, &record.content_hash)?
        {
            self.attachments.insert_revision(
                &existing.id,
                &record.id,
                &existing.storage_reference,
                &existing.content_hash,
                existing.size_bytes,
                &existing.media_type,
                &existing.encryption_context,
                &timestamp,
            )?;
            return Ok(RecordedRevision {
                created: false,
                id: existing.id,
                storage_reference: existing.storage_reference,
            });
        }
        let bytes = self.verified_bytes(record)?;
        let revision_id = Uuid::new_v4().to_string();
        let storage_reference = format!("{REVISIONS_DIRECTORY}/{revision_id}.mlatt");
        let encryption_context = format!("{REVISION_CONTEXT_PREFIX}{revision_id}");
        let envelope = encrypt_attachment_bytes(&bytes, &encryption_context)?;
        let destination = self.managed_destination(&owner.resource_id, &storage_reference)?;
        write_new_managed_file(&destination, &envelope)?;
        if decrypt_attachment_bytes(&envelope, &encryption_context)
            .map(|value| sha256_bytes(&value) != record.content_hash)
            .unwrap_or(true)
        {
            let _ = std::fs::remove_file(&destination);
            return Err(attachment_error(
                "the encrypted revision did not verify; the active attachment is unchanged",
            ));
        }
        if let Err(error) = self.attachments.insert_revision(
            &revision_id,
            &record.id,
            &storage_reference,
            &record.content_hash,
            record.size_bytes,
            &record.media_type,
            &encryption_context,
            &timestamp,
        ) {
            let _ = std::fs::remove_file(&destination);
            return Err(error);
        }
        Ok(RecordedRevision {
            created: true,
            id: revision_id,
            storage_reference,
        })
    }

    fn revision_bytes(
        &self,
        record: &AttachmentRecord,
        revision: &AttachmentRevisionRecord,
    ) -> Result<Vec<u8>, AppError> {
        let resource_id = self.origin_resource_id(record)?;
        let path = self.managed_path(&resource_id, &revision.storage_reference)?;
        let envelope = std::fs::read(&path)
            .map_err(|error| AppError::io("read an encrypted attachment revision", &error))?;
        let plaintext = decrypt_attachment_bytes(&envelope, &revision.encryption_context)?;
        if sha256_bytes(&plaintext) != revision.content_hash {
            return Err(AppError::new(
                AppErrorCode::Crypto,
                "the encrypted revision did not verify against its recorded hash",
            ));
        }
        Ok(plaintext.to_vec())
    }

    fn prune_revisions(&self, resource_id: &str, attachment_id: &str) -> Result<(), AppError> {
        for revision in self
            .attachments
            .list_revisions(attachment_id)?
            .into_iter()
            .skip(MAX_ATTACHMENT_REVISIONS)
        {
            let _ = self.remove_managed_file(resource_id, &revision.storage_reference);
            self.attachments.delete_revision(&revision.id)?;
        }
        Ok(())
    }

    fn attachment_file_inventory(
        &self,
        resource_id: &str,
        record: &AttachmentRecord,
    ) -> Result<AttachmentFileInventory, AppError> {
        let mut inventory = AttachmentFileInventory::default();
        for derivative in self.attachments.list_derivatives_for_payload(
            &record.owner_type,
            &record.owner_id,
            &record.storage_reference,
        )? {
            inventory
                .derivative_references
                .push(derivative.storage_reference);
        }
        for revision in self.attachments.list_revisions(&record.id)? {
            inventory
                .revision_references
                .push(revision.storage_reference);
            inventory.revisions += 1;
        }
        for export in self.attachments.list_exports_for_attachment(&record.id)? {
            match export.status.as_str() {
                "pending" => {
                    if let Some(staging_path) = export.staging_path {
                        inventory.pending_staging_paths.push(staging_path);
                    }
                    inventory.pending_exports += 1;
                }
                "completed" => {
                    inventory.completed_locations.push(export.export_path);
                    inventory.completed_exports += 1;
                }
                _ => {}
            }
        }
        let _ = resource_id;
        Ok(inventory)
    }

    /// A direct attachment purge finalizes every available row that shares the payload. Include
    /// each sibling row's revisions and exports so no managed class is orphaned or unreported.
    fn purge_file_inventory(
        &self,
        resource_id: &str,
        record: &AttachmentRecord,
    ) -> Result<AttachmentFileInventory, AppError> {
        let mut inventory = self.attachment_file_inventory(resource_id, record)?;
        for sibling in self.attachments.list_available_for_payload(
            &record.owner_type,
            &record.owner_id,
            &record.storage_reference,
        )? {
            if sibling.id == record.id {
                continue;
            }
            for revision in self.attachments.list_revisions(&sibling.id)? {
                inventory
                    .revision_references
                    .push(revision.storage_reference);
                inventory.revisions += 1;
            }
            for export in self.attachments.list_exports_for_attachment(&sibling.id)? {
                match export.status.as_str() {
                    "pending" => {
                        if let Some(staging_path) = export.staging_path {
                            inventory.pending_staging_paths.push(staging_path);
                        }
                        inventory.pending_exports += 1;
                    }
                    "completed" => {
                        inventory.completed_locations.push(export.export_path);
                        inventory.completed_exports += 1;
                    }
                    _ => {}
                }
            }
        }
        Ok(inventory)
    }

    fn remove_inventory_files(
        &self,
        resource_id: &str,
        inventory: &AttachmentFileInventory,
    ) -> Result<usize, AppError> {
        let mut derivatives_removed = 0;
        for storage_reference in &inventory.revision_references {
            self.remove_managed_file(resource_id, storage_reference)?;
        }
        for storage_reference in &inventory.derivative_references {
            if self.remove_managed_file(resource_id, storage_reference)? {
                derivatives_removed += 1;
            }
        }
        for staging_path in &inventory.pending_staging_paths {
            self.remove_pending_staging(staging_path)?;
        }
        Ok(derivatives_removed)
    }

    fn remove_pending_staging(&self, staging_path: &str) -> Result<(), AppError> {
        let path = Path::new(staging_path);
        let file_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        if !path.is_absolute()
            || !file_name.starts_with(EXPORT_STAGING_PREFIX)
            || !file_name.ends_with(EXPORT_STAGING_SUFFIX)
        {
            return Err(attachment_error(
                "the pending export staging entry is invalid",
            ));
        }
        match std::fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(AppError::io("remove pending export staging", &error)),
        }
    }

    fn resolve_owner(
        &self,
        resource_id: &str,
        account_id: Option<&str>,
    ) -> Result<AttachmentOwnerContext, AppError> {
        let resource = self.resource(resource_id)?;
        let mut mutable = resource.ownership_status != "archived";
        if let Some(account_id) = account_id {
            let account = self
                .accounts
                .get(resource_id, account_id)?
                .ok_or_else(|| attachment_error("the account does not exist in this resource"))?;
            let account_mutable = account.account_status != "archived";
            mutable = mutable && account_mutable;
            Ok(AttachmentOwnerContext {
                kind: ResourceAttachmentOwnerType::Account,
                id: account.id.clone(),
                resource_id: resource.id.clone(),
                mutable,
            })
        } else {
            Ok(AttachmentOwnerContext {
                kind: ResourceAttachmentOwnerType::Resource,
                id: resource.id.clone(),
                resource_id: resource.id.clone(),
                mutable,
            })
        }
    }

    fn resource(&self, resource_id: &str) -> Result<ResourceRecord, AppError> {
        validate_resource_id(resource_id)?;
        self.resources
            .get(resource_id)?
            .ok_or_else(|| attachment_error("the resource does not exist"))
    }

    fn account_by_id(&self, account_id: &str) -> Result<Option<ResourceAccountRecord>, AppError> {
        self.accounts.get_by_id(account_id)
    }

    fn ensure_mutable(&self, owner: &AttachmentOwnerContext) -> Result<(), AppError> {
        if !owner.mutable {
            return Err(AppError::new(
                AppErrorCode::InvalidResource,
                "archived resources and accounts are read-only",
            ));
        }
        Ok(())
    }

    fn attachment_by_id(&self, attachment_id: &str) -> Result<AttachmentRecord, AppError> {
        self.attachments
            .get_by_id(attachment_id)?
            .ok_or_else(|| attachment_error("the attachment does not exist"))
    }

    fn accessible_attachment(
        &self,
        owner: &AttachmentOwnerContext,
        attachment_id: &str,
    ) -> Result<AttachmentRecord, AppError> {
        let record = self.attachment_by_id(attachment_id)?;
        if !self.owner_has_reference(owner, &record)? {
            return Err(attachment_error(
                "the attachment does not exist for this record",
            ));
        }
        if record.owner_type == "project" {
            return Err(attachment_error(
                "project document attachments are not shown with resource records",
            ));
        }
        Ok(record)
    }

    fn owner_has_reference(
        &self,
        owner: &AttachmentOwnerContext,
        record: &AttachmentRecord,
    ) -> Result<bool, AppError> {
        if record.owner_type == owner.kind.as_str() && record.owner_id == owner.id {
            return Ok(true);
        }
        self.attachments
            .has_owner_reference(&record.id, owner.kind.as_str(), &owner.id)
    }

    fn reference_count(&self, attachment_id: &str) -> Result<usize, AppError> {
        let count = self.attachments.count_owner_references(attachment_id)?;
        Ok(usize::try_from(count).unwrap_or(usize::MAX))
    }

    fn summary(
        &self,
        owner: &AttachmentOwnerContext,
        record: &AttachmentRecord,
    ) -> Result<ResourceAttachmentSummary, AppError> {
        let references = self.attachments.list_owner_references(&record.id)?;
        let payload_available = self.payload_available(record);
        let state = if record.status == "removed" {
            ResourceAttachmentState::Removed
        } else if payload_available {
            ResourceAttachmentState::Available
        } else {
            ResourceAttachmentState::Missing
        };
        let preview = preview_kind(&record.media_type);
        let quarantine_state = if record.quarantine_state == "quarantined" {
            AttachmentQuarantineState::Quarantined
        } else {
            AttachmentQuarantineState::None
        };
        let previewable = state == ResourceAttachmentState::Available
            && quarantine_state == AttachmentQuarantineState::None
            && preview != AttachmentPreviewKind::Unsupported
            && u64::try_from(record.size_bytes).unwrap_or(u64::MAX) <= MAX_ATTACHMENT_PREVIEW_BYTES;
        let reference_count = references.len();
        Ok(ResourceAttachmentSummary {
            id: record.id.clone(),
            display_name: record.display_name.clone(),
            content_hash: record.content_hash.clone(),
            size_bytes: u64::try_from(record.size_bytes).unwrap_or(u64::MAX),
            media_type: record.media_type.clone(),
            state,
            encrypted: record.encryption_format.as_deref() == Some(PRIVATE_ENCRYPTION_FORMAT),
            preview_kind: preview,
            previewable,
            quarantine_state,
            quarantined_at: record.quarantined_at.clone(),
            purged_at: record.purged_at.clone(),
            created_at: record.created_at.clone(),
            origin_label: self.owner_label(&record.owner_type, &record.owner_id),
            owned_here: record.owner_type == owner.kind.as_str() && record.owner_id == owner.id,
            reference_count,
            references: references
                .iter()
                .map(|reference| self.reference_summary(record, reference, reference_count))
                .collect::<Result<Vec<_>, _>>()?,
        })
    }

    fn reference_summary(
        &self,
        record: &AttachmentRecord,
        reference: &AttachmentOwnerReferenceRecord,
        reference_count: usize,
    ) -> Result<ResourceAttachmentReferenceSummary, AppError> {
        Ok(ResourceAttachmentReferenceSummary {
            owner_type: ResourceAttachmentOwnerType::parse(&reference.owner_type)
                .ok_or_else(AppError::database)?,
            owner_id: reference.owner_id.clone(),
            label: self.owner_label(&reference.owner_type, &reference.owner_id),
            is_origin: reference.owner_type == record.owner_type
                && reference.owner_id == record.owner_id,
            removable: reference_count > 1,
        })
    }

    fn owner_label(&self, owner_type: &str, owner_id: &str) -> String {
        match owner_type {
            "resource" => self
                .resources
                .get(owner_id)
                .ok()
                .flatten()
                .map(|resource| format!("Resource: {}", resource.name))
                .unwrap_or_else(|| "Unavailable resource record".to_owned()),
            "account" => self
                .account_by_id(owner_id)
                .ok()
                .flatten()
                .and_then(|account| {
                    self.resources
                        .get(&account.resource_id)
                        .ok()
                        .flatten()
                        .map(|resource| (account, resource))
                })
                .map(|(account, resource)| {
                    format!("Account: {} · {}", account.label, resource.name)
                })
                .unwrap_or_else(|| "Unavailable account record".to_owned()),
            "project" => "Project document attachment".to_owned(),
            _ => "Unavailable record".to_owned(),
        }
    }

    fn detect_attachment(&self, record: &AttachmentRecord) -> Vec<SecretFinding> {
        self.read_private_payload(record)
            .map(|bytes| detect_secrets(&bytes))
            .unwrap_or_default()
    }

    fn payload_available(&self, record: &AttachmentRecord) -> bool {
        self.origin_resource_id(record)
            .ok()
            .and_then(|resource_id| {
                self.managed_path(&resource_id, &record.storage_reference)
                    .ok()
            })
            .map(|path| path.is_file())
            .unwrap_or(false)
    }

    fn verified_bytes(&self, record: &AttachmentRecord) -> Result<Vec<u8>, AppError> {
        let bytes = self.read_private_payload(record)?;
        if sha256_bytes(&bytes) != record.content_hash {
            return Err(attachment_error(
                "the attachment payload no longer matches its recorded content; nothing was read",
            ));
        }
        Ok(bytes)
    }

    fn read_private_payload(&self, record: &AttachmentRecord) -> Result<Vec<u8>, AppError> {
        if record.encryption_format.as_deref() != Some(PRIVATE_ENCRYPTION_FORMAT) {
            return Err(attachment_error(
                "the private attachment has no supported encryption format; nothing was read",
            ));
        }
        let encryption_context = record.encryption_context.as_deref().ok_or_else(|| {
            attachment_error("the private attachment encryption context is missing")
        })?;
        let resource_id = self.origin_resource_id(record)?;
        let path = self.managed_path(&resource_id, &record.storage_reference)?;
        if std::fs::metadata(&path)
            .map(|metadata| metadata.len() > MAX_ATTACHMENT_BYTES + 64 * 1024)
            .unwrap_or(false)
        {
            return Err(attachment_error(
                "the encrypted attachment exceeds the supported size",
            ));
        }
        let envelope = std::fs::read(&path)
            .map_err(|error| AppError::io("read an encrypted attachment", &error))?;
        let plaintext = decrypt_attachment_bytes(&envelope, encryption_context)?;
        Ok(plaintext.to_vec())
    }

    fn origin_resource_id(&self, record: &AttachmentRecord) -> Result<String, AppError> {
        match record.owner_type.as_str() {
            "resource" => {
                validate_resource_id(&record.owner_id)?;
                Ok(record.owner_id.clone())
            }
            "account" => {
                let account = self.account_by_id(&record.owner_id)?.ok_or_else(|| {
                    attachment_error("the account that owns this attachment is unavailable")
                })?;
                validate_resource_id(&account.resource_id)?;
                Ok(account.resource_id)
            }
            _ => Err(attachment_error(
                "project document attachments do not use the resource store",
            )),
        }
    }

    fn resource_store_root(&self) -> Result<PathBuf, AppError> {
        let root = self
            .database
            .data_directory()
            .join(RESOURCE_STORE_DIRECTORY);
        std::fs::create_dir_all(&root)
            .map_err(|error| AppError::io("create the resource attachment store", &error))?;
        let canonical = std::fs::canonicalize(&root)
            .map_err(|error| AppError::io("canonicalize the resource attachment store", &error))?;
        let metadata = std::fs::metadata(&canonical)
            .map_err(|error| AppError::io("inspect the resource attachment store", &error))?;
        if !metadata.is_dir() {
            return Err(attachment_error(
                "the resource attachment store is not a directory",
            ));
        }
        Ok(canonical)
    }

    fn resource_store_directory(&self, resource_id: &str) -> Result<PathBuf, AppError> {
        validate_resource_id(resource_id)?;
        let root = self.resource_store_root()?;
        confined::ensure_directory_chain(&root, &[resource_id])
    }

    fn managed_destination(
        &self,
        resource_id: &str,
        storage_reference: &str,
    ) -> Result<PathBuf, AppError> {
        let relative = confined::normalize_relative_path(storage_reference)?;
        let (directory, file_name) = relative
            .rsplit_once('/')
            .ok_or_else(|| attachment_error("the managed attachment path is invalid"))?;
        let store = self.resource_store_directory(resource_id)?;
        let parts: Vec<&str> = directory.split('/').collect();
        let parent = confined::ensure_directory_chain(&store, &parts)?;
        Ok(parent.join(file_name))
    }

    fn managed_path(
        &self,
        resource_id: &str,
        storage_reference: &str,
    ) -> Result<PathBuf, AppError> {
        validate_resource_id(resource_id)?;
        let relative = confined::normalize_relative_path(storage_reference)?;
        let root = self.resource_store_root()?;
        if confined::has_link_component(&root, &format!("{resource_id}/{relative}")) {
            return Err(attachment_error(
                "the managed attachment path crosses a link that Merlin does not follow",
            ));
        }
        let joined = root.join(resource_id).join(&relative);
        let path = std::fs::canonicalize(&joined)
            .map_err(|_| attachment_error("the managed attachment payload is unavailable"))?;
        if !path.starts_with(&root) {
            return Err(attachment_error(
                "the managed attachment payload is outside the resource store",
            ));
        }
        let metadata = std::fs::metadata(&path)
            .map_err(|_| attachment_error("the managed attachment payload is unavailable"))?;
        if !metadata.is_file() {
            return Err(attachment_error(
                "the managed attachment payload is not a plain file",
            ));
        }
        Ok(path)
    }

    fn remove_managed_file(
        &self,
        resource_id: &str,
        storage_reference: &str,
    ) -> Result<bool, AppError> {
        let Ok(path) = self.managed_path(resource_id, storage_reference) else {
            return Ok(false);
        };
        match std::fs::remove_file(&path) {
            Ok(()) => Ok(true),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(AppError::io("remove a managed attachment file", &error)),
        }
    }
}

fn revision_summary(revision: &AttachmentRevisionRecord) -> ResourceAttachmentRevisionSummary {
    ResourceAttachmentRevisionSummary {
        id: revision.id.clone(),
        content_hash: revision.content_hash.clone(),
        size_bytes: u64::try_from(revision.size_bytes).unwrap_or(u64::MAX),
        media_type: revision.media_type.clone(),
        created_at: revision.created_at.clone(),
    }
}

fn write_export_staging(path: &Path, bytes: &[u8]) -> Result<(), AppError> {
    let outcome = (|| -> Result<(), AppError> {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|error| AppError::io("create an export staging file", &error))?;
        file.write_all(bytes)
            .map_err(|error| AppError::io("write an export staging file", &error))?;
        file.sync_all()
            .map_err(|error| AppError::io("flush an export staging file", &error))?;
        drop(file);
        if sha256_file(path)? != sha256_bytes(bytes) {
            return Err(attachment_error(
                "the staged export did not verify against its hash",
            ));
        }
        Ok(())
    })();
    if let Err(error) = outcome {
        let _ = std::fs::remove_file(path);
        return Err(error);
    }
    Ok(())
}

struct AttachmentOwnerContext {
    kind: ResourceAttachmentOwnerType,
    id: String,
    resource_id: String,
    mutable: bool,
}

fn ensure_available(record: &AttachmentRecord) -> Result<(), AppError> {
    if record.status != "available" {
        return Err(attachment_error("the attachment has been removed"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{write_export_staging, write_new_managed_file, ResourceAttachmentOwnerType};

    #[test]
    fn export_staging_failure_leaves_no_plaintext_file_behind() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let blocker = directory.path().join("blocker");
        fs::write(&blocker, b"not a directory").expect("write blocker");
        let staging = blocker.join(".merlin-export-test.part");
        let error = write_export_staging(&staging, b"plaintext export bytes")
            .expect_err("a blocked parent must fail the staged export");
        assert!(matches!(
            error.code,
            crate::error::AppErrorCode::Io | crate::error::AppErrorCode::PathUnavailable
        ));
        assert!(!staging.exists());
    }

    #[test]
    fn export_staging_writes_verified_same_directory_bytes() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let staging = directory.path().join(".merlin-export-test.part");
        write_export_staging(&staging, b"plaintext export bytes").expect("stage export");
        assert_eq!(
            fs::read(&staging).expect("read staging"),
            b"plaintext export bytes"
        );
    }

    #[test]
    fn owner_types_parse_only_resource_and_account() {
        assert_eq!(
            ResourceAttachmentOwnerType::parse("resource"),
            Some(ResourceAttachmentOwnerType::Resource)
        );
        assert_eq!(
            ResourceAttachmentOwnerType::parse("account"),
            Some(ResourceAttachmentOwnerType::Account)
        );
        assert_eq!(ResourceAttachmentOwnerType::parse("project"), None);
        assert_eq!(ResourceAttachmentOwnerType::parse(""), None);
    }

    #[test]
    fn atomic_publication_failure_removes_the_staging_file() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let destination = directory.path().join("payload.mlatt");
        fs::write(&destination, b"existing bytes").expect("write destination");
        let error = write_new_managed_file(&destination, b"new bytes")
            .expect_err("publishing over an existing file must fail");
        assert_eq!(error.code, crate::error::AppErrorCode::Io);
        let names: Vec<String> = fs::read_dir(directory.path())
            .expect("read directory")
            .map(|entry| {
                entry
                    .expect("directory entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        assert_eq!(names, vec!["payload.mlatt".to_owned()]);
        assert_eq!(
            fs::read(&destination).expect("read destination"),
            b"existing bytes"
        );
    }
}
