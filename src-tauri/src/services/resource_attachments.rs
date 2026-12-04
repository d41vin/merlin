use std::path::PathBuf;

use serde::Serialize;
use uuid::Uuid;

use crate::db::attachments::{
    AttachmentOwnerReferenceRecord, AttachmentRecord, DocsAttachmentsRepository,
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

const RESOURCE_STORE_DIRECTORY: &str = "resource-store";
const ATTACHMENTS_DIRECTORY: &str = "attachments";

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
    pub external_locations: Vec<String>,
    pub secure_deletion_limited: bool,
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
        let staging = confined::stage_bytes(&export_path, &bytes)?;
        if let Err(error) = atomic::publish_new_file(&staging, &export_path) {
            let _ = std::fs::remove_file(&staging);
            return Err(error);
        }
        let expected = sha256_bytes(&bytes);
        let actual = match sha256_file(&export_path) {
            Ok(actual) => actual,
            Err(error) => {
                let _ = std::fs::remove_file(&export_path);
                return Err(error);
            }
        };
        if actual != expected {
            let _ = std::fs::remove_file(&export_path);
            return Err(AppError::new(
                AppErrorCode::RecoveryRequired,
                "the exported attachment did not verify; the managed copy was retained",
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
        let derivatives = self.attachments.list_derivatives_for_payload(
            &record.owner_type,
            &record.owner_id,
            &record.storage_reference,
        )?;
        for derivative in &derivatives {
            let _ = self.remove_managed_file(
                self.origin_resource_id(&record)?.as_str(),
                &derivative.storage_reference,
            )?;
        }
        let payload_removed = self.remove_managed_file(
            self.origin_resource_id(&record)?.as_str(),
            &record.storage_reference,
        )?;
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
            external_locations: Vec::new(),
            secure_deletion_limited: true,
        })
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

    use super::{write_new_managed_file, ResourceAttachmentOwnerType};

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
