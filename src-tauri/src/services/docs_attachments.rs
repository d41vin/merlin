use std::io::Read;
use std::path::{Path, PathBuf};

use serde::Serialize;
use uuid::Uuid;

use crate::db::attachments::{
    AttachmentDerivativeRecord, AttachmentRecord, DocsAttachmentsRepository,
};
use crate::db::{utc_timestamp, AppDatabase};
use crate::error::{AppError, AppErrorCode};
use crate::filesystem::hash::{sha256_bytes, sha256_file};
use crate::filesystem::path::RegisteredRoot;
use crate::filesystem::{atomic, confined};
use crate::security::attachment_envelope::{decrypt_attachment_bytes, encrypt_attachment_bytes};
use crate::security::secret_detection::{describe_findings, detect_secrets, SecretFinding};
use crate::services::docs::{file_kind, DocsFileKind};
use crate::services::projects::{DocsRootStatus, ProjectService};

pub(crate) const MAX_ATTACHMENT_BYTES: u64 = 32 * 1024 * 1024;
pub(crate) const MAX_ATTACHMENT_PREVIEW_BYTES: u64 = 8 * 1024 * 1024;
const MAX_DISPLAY_NAME_LENGTH: usize = 200;
const ATTACHMENTS_DIRECTORY: &str = "attachments";
const PREVIEWS_DIRECTORY: &str = "previews";
const SHARED_ASSETS_PREFIX: &str = "assets";
const PRIVATE_REFERENCE_PREFIX: &str = ".merlin-attachments";
pub(crate) const PRIVATE_ENCRYPTION_FORMAT: &str = "mlattch1";
pub(crate) const PRIVATE_PAYLOAD_CONTEXT_PREFIX: &str = "attachment-payload:v1:";
const DERIVATIVE_CONTEXT_PREFIX: &str = "attachment-derivative:v1:";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AttachmentClassification {
    Shared,
    Private,
}

impl AttachmentClassification {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "shared" => Some(Self::Shared),
            "private" => Some(Self::Private),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Shared => "shared",
            Self::Private => "private",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AttachmentState {
    Available,
    Missing,
    Removed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AttachmentPreviewKind {
    Image,
    Markdown,
    Text,
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AttachmentDerivativeKind {
    Preview,
    Thumbnail,
    Version,
}

impl AttachmentDerivativeKind {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "preview" => Some(Self::Preview),
            "thumbnail" => Some(Self::Thumbnail),
            "version" => Some(Self::Version),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Preview => "preview",
            Self::Thumbnail => "thumbnail",
            Self::Version => "version",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AttachmentQuarantineState {
    None,
    Quarantined,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentSummary {
    pub id: String,
    pub classification: AttachmentClassification,
    pub display_name: String,
    pub content_hash: String,
    pub size_bytes: u64,
    pub media_type: String,
    pub state: AttachmentState,
    pub encrypted: bool,
    pub preview_kind: AttachmentPreviewKind,
    pub previewable: bool,
    pub reference_count: usize,
    pub document_references: Vec<String>,
    pub reference_markdown: String,
    pub quarantine_state: AttachmentQuarantineState,
    pub quarantined_at: Option<String>,
    pub purged_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum AttachmentImportOutcome {
    Imported {
        attachment: AttachmentSummary,
        deduplicated: bool,
    },
    Refused {
        findings: Vec<SecretFinding>,
        reasons: Vec<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentQuarantineResult {
    pub attachment: AttachmentSummary,
    pub findings: Vec<SecretFinding>,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentPurgeResult {
    pub attachment_id: String,
    pub display_name: String,
    pub affected_attachments: usize,
    pub derivatives_removed: usize,
    pub payload_removed: bool,
    pub external_locations: Vec<String>,
    pub secure_deletion_limited: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentReferenceResult {
    pub attachment_id: String,
    pub document_path: String,
    pub reference_markdown: String,
    pub reference_count: usize,
    pub created: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentExportResult {
    pub attachment_id: String,
    pub export_path: String,
    pub content_hash: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AttachmentPayloadRemoval {
    Deleted,
    Retained,
    Missing,
    NotApplicable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentRemovalResult {
    pub attachment_id: String,
    pub display_name: String,
    pub payload_removed: bool,
    pub payload_removal: AttachmentPayloadRemoval,
    pub shared_file_preserved: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachmentContent {
    pub media_type: String,
    pub preview_kind: AttachmentPreviewKind,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentDerivativeSummary {
    pub id: String,
    pub attachment_id: String,
    pub kind: AttachmentDerivativeKind,
    pub content_hash: String,
    pub size_bytes: u64,
    pub media_type: String,
    pub encrypted: bool,
    pub created_at: String,
}

pub struct DocsAttachmentsService<'a> {
    database: &'a AppDatabase,
    projects: ProjectService<'a>,
    attachments: DocsAttachmentsRepository<'a>,
}

impl<'a> DocsAttachmentsService<'a> {
    pub fn new(database: &'a AppDatabase) -> Self {
        Self {
            database,
            projects: ProjectService::new(database),
            attachments: DocsAttachmentsRepository::new(database),
        }
    }

    pub fn list(&self, project_id: &str) -> Result<Vec<AttachmentSummary>, AppError> {
        let context = self.context(project_id)?;
        self.attachments
            .list("project", project_id)?
            .iter()
            .map(|record| self.summary(&context, record))
            .collect()
    }

    pub fn import_private(
        &self,
        project_id: &str,
        source_path: &str,
        display_name: Option<&str>,
        redaction_confirmed: bool,
    ) -> Result<AttachmentImportOutcome, AppError> {
        let _operation = self.database.try_lock_docs_filesystem_operation()?;
        let context = self.context(project_id)?;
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
                "project",
                project_id,
                None,
                "import_refused",
                Some(&categories_of(&findings)),
                Some("import_refused"),
                &utc_timestamp()?,
            )?;
            return Ok(AttachmentImportOutcome::Refused {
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

        if let Some(existing) =
            self.attachments
                .find_available_private_by_hash("project", project_id, &content_hash)?
        {
            if self
                .read_private_payload(&context, &existing)
                .map(|value| sha256_bytes(&value) == content_hash)
                .unwrap_or(false)
            {
                let storage_reference = existing.storage_reference.clone();
                let encryption_context = existing.encryption_context.clone();
                let id = Uuid::new_v4().to_string();
                let timestamp = utc_timestamp()?;
                self.attachments.insert(
                    &id,
                    "project",
                    project_id,
                    AttachmentClassification::Private.as_str(),
                    &name,
                    &storage_reference,
                    &content_hash,
                    size_bytes,
                    media_type,
                    Some(PRIVATE_ENCRYPTION_FORMAT),
                    encryption_context.as_deref(),
                    &timestamp,
                )?;
                let record = self
                    .attachments
                    .get("project", project_id, &id)?
                    .ok_or_else(database_lost)?;
                return Ok(AttachmentImportOutcome::Imported {
                    attachment: self.summary(&context, &record)?,
                    deduplicated: true,
                });
            }
        }

        let payload_id = Uuid::new_v4().to_string();
        let storage_reference = format!("{ATTACHMENTS_DIRECTORY}/{payload_id}.mlatt");
        let encryption_context = format!("{PRIVATE_PAYLOAD_CONTEXT_PREFIX}{payload_id}");
        let envelope = encrypt_attachment_bytes(&bytes, &encryption_context)?;
        let destination = self.managed_destination(&context, &storage_reference)?;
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
            "project",
            project_id,
            AttachmentClassification::Private.as_str(),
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
        let record = self
            .attachments
            .get("project", project_id, &id)?
            .ok_or_else(database_lost)?;
        Ok(AttachmentImportOutcome::Imported {
            attachment: self.summary(&context, &record)?,
            deduplicated: false,
        })
    }

    pub fn register_shared(
        &self,
        project_id: &str,
        relative_path: &str,
    ) -> Result<AttachmentSummary, AppError> {
        let context = self.context(project_id)?;
        let root = context
            .docs_root
            .as_ref()
            .ok_or_else(|| attachment_error("the Docs root is unavailable"))?;
        let relative_path = confined::normalize_relative_path(relative_path)?;
        let first = relative_path.split('/').next().unwrap_or_default();
        if !first.eq_ignore_ascii_case(SHARED_ASSETS_PREFIX) {
            return Err(attachment_error(
                "shared attachments must live under assets/ inside the Docs root",
            ));
        }
        if file_kind(&relative_path) != DocsFileKind::File {
            return Err(attachment_error(
                "Markdown documents are not shared binary assets",
            ));
        }
        let path = confined::confined_regular_file(root, &relative_path)?;
        let metadata = std::fs::metadata(&path)
            .map_err(|_| attachment_error("the shared asset is unavailable"))?;
        if metadata.len() > MAX_ATTACHMENT_BYTES {
            return Err(attachment_error(
                "the shared asset exceeds the supported size",
            ));
        }
        let bytes = read_limited_file(&path, MAX_ATTACHMENT_BYTES)?;
        let content_hash = sha256_bytes(&bytes);
        let media_type = media_type_for_name(&relative_path);
        let size_bytes = i64::try_from(bytes.len()).unwrap_or(i64::MAX);
        let name = display_name_from_path(&relative_path);

        let record = match self.attachments.find_shared(project_id, &relative_path)? {
            Some(existing) => {
                if existing.quarantine_state == "quarantined" {
                    return Err(sensitive_error(
                        "this shared asset is quarantined; purge its registration before registering it again",
                    ));
                }
                if existing.content_hash != content_hash
                    || existing.size_bytes != size_bytes
                    || existing.media_type != media_type
                {
                    self.attachments.update_shared_metadata(
                        &existing.id,
                        &content_hash,
                        size_bytes,
                        media_type,
                    )?;
                }
                self.attachments
                    .get("project", project_id, &existing.id)?
                    .ok_or_else(database_lost)?
            }
            None => {
                let id = Uuid::new_v4().to_string();
                let timestamp = utc_timestamp()?;
                self.attachments.insert(
                    &id,
                    "project",
                    project_id,
                    AttachmentClassification::Shared.as_str(),
                    &name,
                    &relative_path,
                    &content_hash,
                    size_bytes,
                    media_type,
                    None,
                    None,
                    &timestamp,
                )?;
                self.attachments
                    .get("project", project_id, &id)?
                    .ok_or_else(database_lost)?
            }
        };
        self.summary(&context, &record)
    }

    pub fn add_reference(
        &self,
        project_id: &str,
        attachment_id: &str,
        document_path: &str,
    ) -> Result<AttachmentReferenceResult, AppError> {
        let record = self.available_attachment(project_id, attachment_id)?;
        ensure_not_quarantined(&record)?;
        let document_path = normalize_reference_document(document_path)?;
        let created = self.attachments.insert_reference(
            &Uuid::new_v4().to_string(),
            project_id,
            &record.id,
            &document_path,
            &utc_timestamp()?,
        )?;
        let reference_count = self
            .attachments
            .list_references(project_id, &record.id)?
            .len();
        Ok(AttachmentReferenceResult {
            attachment_id: record.id.clone(),
            document_path,
            reference_markdown: reference_markdown(&record),
            reference_count,
            created,
        })
    }

    pub fn remove_reference(
        &self,
        project_id: &str,
        attachment_id: &str,
        document_path: &str,
    ) -> Result<AttachmentReferenceResult, AppError> {
        let record = self.attachment(project_id, attachment_id)?;
        let document_path = normalize_reference_document(document_path)?;
        let removed = self
            .attachments
            .delete_reference(project_id, &record.id, &document_path)?;
        let reference_count = self
            .attachments
            .list_references(project_id, &record.id)?
            .len();
        Ok(AttachmentReferenceResult {
            attachment_id: record.id.clone(),
            document_path,
            reference_markdown: reference_markdown(&record),
            reference_count,
            created: removed,
        })
    }

    pub fn remove_attachment(
        &self,
        project_id: &str,
        attachment_id: &str,
    ) -> Result<AttachmentRemovalResult, AppError> {
        let _operation = self.database.try_lock_docs_filesystem_operation()?;
        let context = self.context(project_id)?;
        let record = self.attachment(project_id, attachment_id)?;
        if record.status != "available" {
            return Err(attachment_error(
                "the attachment was already removed or is unavailable",
            ));
        }
        if record.quarantine_state == "quarantined" {
            return Err(sensitive_error(
                "a quarantined attachment must be purged rather than removed",
            ));
        }
        let references = self.attachments.list_references(project_id, &record.id)?;
        if !references.is_empty() {
            return Err(attachment_error(
                "other documents still reference this attachment; remove those references first",
            ));
        }
        let classification =
            AttachmentClassification::parse(&record.classification).ok_or_else(database_lost)?;
        let timestamp = utc_timestamp()?;
        self.attachments.mark_removed(&record.id, &timestamp)?;

        if classification == AttachmentClassification::Shared {
            return Ok(AttachmentRemovalResult {
                attachment_id: record.id,
                display_name: record.display_name,
                payload_removed: false,
                payload_removal: AttachmentPayloadRemoval::NotApplicable,
                shared_file_preserved: true,
            });
        }

        let derivative_references = self
            .attachments
            .delete_derivatives_for_payload(project_id, &record.storage_reference)?;
        for reference in derivative_references {
            self.remove_managed_file(&context, &reference)?;
        }

        let remaining = self.attachments.count_available_by_storage_reference(
            "project",
            project_id,
            &record.storage_reference,
        )?;
        if remaining > 0 {
            return Ok(AttachmentRemovalResult {
                attachment_id: record.id,
                display_name: record.display_name,
                payload_removed: false,
                payload_removal: AttachmentPayloadRemoval::Retained,
                shared_file_preserved: false,
            });
        }
        let payload_removed = self.remove_managed_file(&context, &record.storage_reference)?;
        Ok(AttachmentRemovalResult {
            attachment_id: record.id,
            display_name: record.display_name,
            payload_removed,
            payload_removal: if payload_removed {
                AttachmentPayloadRemoval::Deleted
            } else {
                AttachmentPayloadRemoval::Missing
            },
            shared_file_preserved: false,
        })
    }

    pub fn quarantine(
        &self,
        project_id: &str,
        attachment_id: &str,
    ) -> Result<AttachmentQuarantineResult, AppError> {
        let context = self.context(project_id)?;
        let record = self.available_attachment(project_id, attachment_id)?;
        let findings = self.detect_attachment(&context, &record);
        if record.quarantine_state != "quarantined" {
            let timestamp = utc_timestamp()?;
            self.attachments.set_quarantined(&record.id, &timestamp)?;
            self.attachments.insert_security_event(
                &Uuid::new_v4().to_string(),
                "project",
                project_id,
                Some(&record.id),
                "quarantined",
                categories_option(&findings).as_deref(),
                Some("user_reported"),
                &timestamp,
            )?;
        }
        let record = self.attachment(project_id, attachment_id)?;
        Ok(AttachmentQuarantineResult {
            attachment: self.summary(&context, &record)?,
            reasons: describe_findings(&findings),
            findings,
        })
    }

    pub fn purge(
        &self,
        project_id: &str,
        attachment_id: &str,
    ) -> Result<AttachmentPurgeResult, AppError> {
        let _operation = self.database.try_lock_docs_filesystem_operation()?;
        let context = self.context(project_id)?;
        let record = self.attachment(project_id, attachment_id)?;
        if record.quarantine_state != "quarantined" {
            return Err(sensitive_error(
                "quarantine the attachment before purging its managed copies",
            ));
        }
        if record.status != "available" {
            return Err(attachment_error(
                "the attachment is already removed or purged",
            ));
        }
        let classification =
            AttachmentClassification::parse(&record.classification).ok_or_else(database_lost)?;
        let findings = self.detect_attachment(&context, &record);
        let timestamp = utc_timestamp()?;
        let derivatives = self.attachments.list_derivatives_for_payload(
            "project",
            project_id,
            &record.storage_reference,
        )?;
        let mut derivatives_removed = 0;
        for derivative in &derivatives {
            if self.remove_managed_file(&context, &derivative.storage_reference)? {
                derivatives_removed += 1;
            }
        }
        let (payload_removed, external_locations) = if classification
            == AttachmentClassification::Shared
        {
            let mut locations = Vec::new();
            if let Some(root) = context.docs_root.as_ref() {
                if let Ok(path) = confined::confined_regular_file(root, &record.storage_reference) {
                    locations.push(path.to_string_lossy().into_owned());
                }
            }
            (false, locations)
        } else {
            (
                self.remove_managed_file(&context, &record.storage_reference)?,
                Vec::new(),
            )
        };
        let affected_attachments = self.attachments.finalize_purge(
            "project",
            project_id,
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
        Ok(AttachmentPurgeResult {
            attachment_id: record.id,
            display_name: record.display_name,
            affected_attachments,
            derivatives_removed,
            payload_removed,
            external_locations,
            secure_deletion_limited: true,
        })
    }

    pub fn read(
        &self,
        project_id: &str,
        attachment_id: &str,
    ) -> Result<AttachmentContent, AppError> {
        let context = self.context(project_id)?;
        let record = self.available_attachment(project_id, attachment_id)?;
        ensure_not_quarantined(&record)?;
        let preview_kind = preview_kind(&record.media_type);
        if preview_kind == AttachmentPreviewKind::Unsupported {
            return Err(attachment_error(
                "this attachment type cannot be previewed safely in Merlin",
            ));
        }
        if u64::try_from(record.size_bytes).unwrap_or(u64::MAX) > MAX_ATTACHMENT_PREVIEW_BYTES {
            return Err(attachment_error(
                "the attachment is too large for the in-app preview",
            ));
        }
        let bytes = self.verified_bytes(&context, &record)?;
        Ok(AttachmentContent {
            media_type: record.media_type,
            preview_kind,
            bytes,
        })
    }

    pub fn export(
        &self,
        project_id: &str,
        attachment_id: &str,
        destination_directory: &str,
    ) -> Result<AttachmentExportResult, AppError> {
        let _operation = self.database.try_lock_docs_filesystem_operation()?;
        let context = self.context(project_id)?;
        let record = self.available_attachment(project_id, attachment_id)?;
        ensure_not_quarantined(&record)?;
        let bytes = self.verified_bytes(&context, &record)?;
        let destination = resolve_export_directory(destination_directory)?;
        let export_path = unique_export_path(&destination, &record.display_name)?;
        let staging = confined::stage_bytes(&export_path, &bytes)?;
        if let Err(error) = atomic::publish_new_file(&staging, &export_path) {
            let _ = std::fs::remove_file(&staging);
            return Err(error);
        }
        let expected = sha256_bytes(&bytes);
        if sha256_file(&export_path)? != expected {
            return Err(AppError::new(
                AppErrorCode::RecoveryRequired,
                "the exported attachment did not verify; the managed copy was retained",
            ));
        }
        Ok(AttachmentExportResult {
            attachment_id: record.id,
            export_path: export_path.to_string_lossy().into_owned(),
            content_hash: expected,
            size_bytes: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
        })
    }

    /// Stores an authenticated-encryption managed derivative. No derivative is generated by the
    /// attachment UI yet; this is the only supported storage path for a future preview, thumbnail,
    /// or version so plaintext derivatives cannot appear in the Project Store.
    pub fn store_derivative(
        &self,
        project_id: &str,
        attachment_id: &str,
        kind: &str,
        bytes: &[u8],
        media_type: &str,
    ) -> Result<AttachmentDerivativeSummary, AppError> {
        let _operation = self.database.try_lock_docs_filesystem_operation()?;
        let context = self.context(project_id)?;
        let record = self.available_attachment(project_id, attachment_id)?;
        let kind = AttachmentDerivativeKind::parse(kind)
            .ok_or_else(|| attachment_error("the derivative kind is not supported"))?;
        ensure_not_quarantined(&record)?;
        if bytes.is_empty() || bytes.len() as u64 > MAX_ATTACHMENT_BYTES {
            return Err(attachment_error(
                "the derivative content is empty or exceeds the supported size",
            ));
        }
        let media_type = validate_media_type(media_type)?;
        let derivative_id = Uuid::new_v4().to_string();
        let storage_reference = format!("{PREVIEWS_DIRECTORY}/{derivative_id}.mlatt");
        let encryption_context = format!("{DERIVATIVE_CONTEXT_PREFIX}{derivative_id}");
        let envelope = encrypt_attachment_bytes(bytes, &encryption_context)?;
        let destination = self.managed_destination(&context, &storage_reference)?;
        write_new_managed_file(&destination, &envelope)?;
        let content_hash = sha256_bytes(bytes);
        let timestamp = utc_timestamp()?;
        if let Err(error) = self.attachments.insert_derivative(
            &derivative_id,
            project_id,
            &record.id,
            kind.as_str(),
            &storage_reference,
            &content_hash,
            i64::try_from(bytes.len()).unwrap_or(i64::MAX),
            media_type,
            &encryption_context,
            &timestamp,
        ) {
            let _ = std::fs::remove_file(&destination);
            return Err(error);
        }
        Ok(AttachmentDerivativeSummary {
            id: derivative_id,
            attachment_id: record.id,
            kind,
            content_hash,
            size_bytes: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
            media_type: media_type.to_owned(),
            encrypted: true,
            created_at: timestamp,
        })
    }

    pub fn list_derivatives(
        &self,
        project_id: &str,
        attachment_id: &str,
    ) -> Result<Vec<AttachmentDerivativeSummary>, AppError> {
        self.attachment(project_id, attachment_id)?;
        self.attachments
            .list_derivatives(project_id, attachment_id)?
            .iter()
            .map(derivative_summary)
            .collect()
    }

    fn context(&self, project_id: &str) -> Result<AttachmentContext, AppError> {
        let project = self.projects.get_project(project_id)?;
        let docs_root = match project.docs_root.as_ref() {
            Some(root) => {
                if root.status != DocsRootStatus::Active {
                    None
                } else if root.available {
                    Some(
                        RegisteredRoot::register(Path::new(&root.path)).map_err(|_| {
                            attachment_error("the Docs root is unavailable for attachments")
                        })?,
                    )
                } else {
                    None
                }
            }
            None => None,
        };
        Ok(AttachmentContext {
            project_store_path: PathBuf::from(project.project_store_path),
            docs_root,
        })
    }

    fn attachment(
        &self,
        project_id: &str,
        attachment_id: &str,
    ) -> Result<AttachmentRecord, AppError> {
        self.attachments
            .get("project", project_id, attachment_id)?
            .ok_or_else(|| attachment_error("the attachment does not exist in this project"))
    }

    fn available_attachment(
        &self,
        project_id: &str,
        attachment_id: &str,
    ) -> Result<AttachmentRecord, AppError> {
        let record = self.attachment(project_id, attachment_id)?;
        if record.status != "available" {
            return Err(attachment_error("the attachment has been removed"));
        }
        Ok(record)
    }

    fn summary(
        &self,
        context: &AttachmentContext,
        record: &AttachmentRecord,
    ) -> Result<AttachmentSummary, AppError> {
        let classification =
            AttachmentClassification::parse(&record.classification).ok_or_else(database_lost)?;
        let references = self
            .attachments
            .list_references(&record.owner_id, &record.id)?;
        let payload_available = self.payload_available(context, record);
        let state = if record.status == "removed" {
            AttachmentState::Removed
        } else if payload_available {
            AttachmentState::Available
        } else {
            AttachmentState::Missing
        };
        let preview_kind = preview_kind(&record.media_type);
        let quarantine_state = if record.quarantine_state == "quarantined" {
            AttachmentQuarantineState::Quarantined
        } else {
            AttachmentQuarantineState::None
        };
        let previewable = state == AttachmentState::Available
            && quarantine_state == AttachmentQuarantineState::None
            && preview_kind != AttachmentPreviewKind::Unsupported
            && u64::try_from(record.size_bytes).unwrap_or(u64::MAX) <= MAX_ATTACHMENT_PREVIEW_BYTES;
        Ok(AttachmentSummary {
            id: record.id.clone(),
            classification,
            display_name: record.display_name.clone(),
            content_hash: record.content_hash.clone(),
            size_bytes: u64::try_from(record.size_bytes).unwrap_or(u64::MAX),
            media_type: record.media_type.clone(),
            state,
            encrypted: classification == AttachmentClassification::Private,
            preview_kind,
            previewable,
            reference_count: references.len(),
            document_references: references
                .into_iter()
                .map(|reference| reference.document_path)
                .collect(),
            reference_markdown: reference_markdown(record),
            quarantine_state,
            quarantined_at: record.quarantined_at.clone(),
            purged_at: record.purged_at.clone(),
            created_at: record.created_at.clone(),
        })
    }

    fn detect_attachment(
        &self,
        context: &AttachmentContext,
        record: &AttachmentRecord,
    ) -> Vec<SecretFinding> {
        match record.classification.as_str() {
            "private" => self
                .read_private_payload(context, record)
                .map(|bytes| detect_secrets(&bytes))
                .unwrap_or_default(),
            "shared" => context
                .docs_root
                .as_ref()
                .and_then(|root| {
                    confined::confined_regular_file(root, &record.storage_reference).ok()
                })
                .and_then(|path| read_limited_file(&path, MAX_ATTACHMENT_BYTES).ok())
                .map(|bytes| detect_secrets(&bytes))
                .unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    fn payload_available(&self, context: &AttachmentContext, record: &AttachmentRecord) -> bool {
        match record.classification.as_str() {
            "private" => self
                .managed_path(&context.project_store_path, &record.storage_reference)
                .map(|path| path.is_file())
                .unwrap_or(false),
            "shared" => context
                .docs_root
                .as_ref()
                .and_then(|root| {
                    confined::confined_regular_file(root, &record.storage_reference).ok()
                })
                .map(|path| path.is_file())
                .unwrap_or(false),
            _ => false,
        }
    }

    fn verified_bytes(
        &self,
        context: &AttachmentContext,
        record: &AttachmentRecord,
    ) -> Result<Vec<u8>, AppError> {
        let bytes = match record.classification.as_str() {
            "private" => self.read_private_payload(context, record)?,
            "shared" => {
                let root = context
                    .docs_root
                    .as_ref()
                    .ok_or_else(|| attachment_error("the shared Docs root is unavailable"))?;
                let path = confined::confined_regular_file(root, &record.storage_reference)?;
                if std::fs::metadata(&path)
                    .map(|metadata| metadata.len() > MAX_ATTACHMENT_BYTES)
                    .unwrap_or(false)
                {
                    return Err(attachment_error(
                        "the shared asset exceeds the supported size",
                    ));
                }
                read_limited_file(&path, MAX_ATTACHMENT_BYTES)?
            }
            _ => return Err(database_lost()),
        };
        if sha256_bytes(&bytes) != record.content_hash {
            return Err(attachment_error(
                "the attachment payload no longer matches its recorded content; nothing was read",
            ));
        }
        Ok(bytes)
    }

    fn read_private_payload(
        &self,
        context: &AttachmentContext,
        record: &AttachmentRecord,
    ) -> Result<Vec<u8>, AppError> {
        if record.encryption_format.as_deref() != Some(PRIVATE_ENCRYPTION_FORMAT) {
            return Err(attachment_error(
                "the private attachment has no supported encryption format; nothing was read",
            ));
        }
        let encryption_context = record.encryption_context.as_deref().ok_or_else(|| {
            attachment_error("the private attachment encryption context is missing")
        })?;
        let path = self.managed_path(&context.project_store_path, &record.storage_reference)?;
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

    fn managed_destination(
        &self,
        context: &AttachmentContext,
        storage_reference: &str,
    ) -> Result<PathBuf, AppError> {
        let relative = confined::normalize_relative_path(storage_reference)?;
        let (directory, file_name) = relative
            .rsplit_once('/')
            .ok_or_else(|| attachment_error("the managed attachment path is invalid"))?;
        let store = canonical_store(&context.project_store_path)?;
        let parts: Vec<&str> = directory.split('/').collect();
        let parent = confined::ensure_directory_chain(&store, &parts)?;
        Ok(parent.join(file_name))
    }

    fn managed_path(
        &self,
        project_store_path: &Path,
        storage_reference: &str,
    ) -> Result<PathBuf, AppError> {
        let relative = confined::normalize_relative_path(storage_reference)?;
        let store = canonical_store(project_store_path)?;
        let path = std::fs::canonicalize(store.join(&relative))
            .map_err(|_| attachment_error("the managed attachment payload is unavailable"))?;
        if !path.starts_with(&store) {
            return Err(attachment_error(
                "the managed attachment payload is outside the Project Store",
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
        context: &AttachmentContext,
        storage_reference: &str,
    ) -> Result<bool, AppError> {
        let Ok(path) = self.managed_path(&context.project_store_path, storage_reference) else {
            return Ok(false);
        };
        match std::fs::remove_file(&path) {
            Ok(()) => Ok(true),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(AppError::io("remove a managed attachment file", &error)),
        }
    }
}

struct AttachmentContext {
    project_store_path: PathBuf,
    docs_root: Option<RegisteredRoot>,
}

fn derivative_summary(
    record: &AttachmentDerivativeRecord,
) -> Result<AttachmentDerivativeSummary, AppError> {
    Ok(AttachmentDerivativeSummary {
        id: record.id.clone(),
        attachment_id: record.attachment_id.clone(),
        kind: AttachmentDerivativeKind::parse(&record.derivative_kind).ok_or_else(database_lost)?,
        content_hash: record.content_hash.clone(),
        size_bytes: u64::try_from(record.size_bytes).unwrap_or(u64::MAX),
        media_type: record.media_type.clone(),
        encrypted: true,
        created_at: record.created_at.clone(),
    })
}

pub(crate) fn read_source_file(source_path: &str) -> Result<Vec<u8>, AppError> {
    let trimmed = source_path.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        return Err(attachment_error("the attachment source path is invalid"));
    }
    let path = Path::new(trimmed);
    if !path.is_absolute() {
        return Err(attachment_error(
            "the attachment source path must be absolute",
        ));
    }
    let metadata = std::fs::symlink_metadata(path)
        .map_err(|_| attachment_error("the attachment source file is unavailable"))?;
    if confined::is_link_like(&metadata) || !metadata.is_file() {
        return Err(attachment_error(
            "the attachment source must be a plain file that Merlin does not follow through a link",
        ));
    }
    if metadata.len() > MAX_ATTACHMENT_BYTES {
        return Err(attachment_error(
            "the attachment exceeds the supported size",
        ));
    }
    read_limited_file(path, MAX_ATTACHMENT_BYTES)
}

pub(crate) fn read_limited_file(path: &Path, limit: u64) -> Result<Vec<u8>, AppError> {
    let file = std::fs::File::open(path)
        .map_err(|error| AppError::io("open an attachment file", &error))?;
    let mut bytes = Vec::new();
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| AppError::io("read an attachment file", &error))?;
    if bytes.len() as u64 > limit {
        return Err(attachment_error(
            "the attachment exceeds the supported size",
        ));
    }
    Ok(bytes)
}

fn canonical_store(project_store_path: &Path) -> Result<PathBuf, AppError> {
    std::fs::canonicalize(project_store_path)
        .map_err(|_| attachment_error("the Project Store is unavailable"))
}

pub(crate) fn write_new_managed_file(destination: &Path, bytes: &[u8]) -> Result<(), AppError> {
    let staging = confined::stage_bytes(destination, bytes)?;
    if let Err(error) = atomic::publish_new_file(&staging, destination) {
        let _ = std::fs::remove_file(&staging);
        return Err(error);
    }
    Ok(())
}

pub(crate) fn resolve_export_directory(destination_directory: &str) -> Result<PathBuf, AppError> {
    let trimmed = destination_directory.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        return Err(attachment_error("the export folder is invalid"));
    }
    let path = Path::new(trimmed);
    if !path.is_absolute() {
        return Err(attachment_error(
            "the export folder must be an absolute path",
        ));
    }
    let metadata = std::fs::symlink_metadata(path)
        .map_err(|_| attachment_error("the export folder is unavailable"))?;
    if confined::is_link_like(&metadata) || !metadata.is_dir() {
        return Err(attachment_error(
            "the export destination must be a plain folder",
        ));
    }
    std::fs::canonicalize(path).map_err(|_| attachment_error("the export folder is unavailable"))
}

pub(crate) fn unique_export_path(
    directory: &Path,
    display_name: &str,
) -> Result<PathBuf, AppError> {
    let base = safe_file_name(display_name);
    let (stem, extension) = match base.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() && !extension.is_empty() => {
            (stem, Some(extension))
        }
        _ => (base.as_str(), None),
    };
    for attempt in 0..50 {
        let suffix = if attempt == 0 {
            String::new()
        } else {
            format!(" ({attempt})")
        };
        let name = match extension {
            Some(extension) => format!("{stem}{suffix}.{extension}"),
            None => format!("{stem}{suffix}"),
        };
        let candidate = directory.join(name);
        if std::fs::symlink_metadata(&candidate).is_err() {
            return Ok(candidate);
        }
    }
    Err(attachment_error("a unique export path could not be found"))
}

fn safe_file_name(display_name: &str) -> String {
    let mut name: String = display_name
        .chars()
        .map(|character| {
            if character.is_control() || r#"<>:"/\|?*"#.contains(character) {
                '_'
            } else {
                character
            }
        })
        .collect();
    name = name.trim().trim_matches('.').trim().to_owned();
    if name.is_empty() {
        name.push_str("attachment");
    }
    let reserved = [
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
        "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    let stem = name.split('.').next().unwrap_or_default();
    if reserved
        .iter()
        .any(|value| stem.eq_ignore_ascii_case(value))
    {
        name = format!("_{name}");
    }
    if name.chars().count() > 120 {
        name = name.chars().take(120).collect();
    }
    name
}

pub(crate) fn validate_display_name(value: &str) -> Result<String, AppError> {
    let trimmed = value.trim();
    if trimmed.is_empty()
        || trimmed.chars().count() > MAX_DISPLAY_NAME_LENGTH
        || trimmed.chars().any(char::is_control)
    {
        return Err(attachment_error("the attachment display name is invalid"));
    }
    Ok(trimmed.to_owned())
}

pub(crate) fn display_name_from_path(value: &str) -> String {
    Path::new(value)
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .map(|name| name.chars().take(MAX_DISPLAY_NAME_LENGTH).collect())
        .unwrap_or_else(|| "attachment".to_owned())
}

fn validate_media_type(value: &str) -> Result<&str, AppError> {
    let trimmed = value.trim();
    if trimmed.is_empty()
        || trimmed.len() > 120
        || trimmed
            .chars()
            .any(|character| !(character.is_ascii_alphanumeric() || "/+-.".contains(character)))
    {
        return Err(attachment_error("the attachment media type is invalid"));
    }
    Ok(trimmed)
}

fn normalize_reference_document(value: &str) -> Result<String, AppError> {
    let normalized = confined::normalize_relative_path(value)?;
    if !matches!(
        file_kind(&normalized),
        DocsFileKind::Markdown | DocsFileKind::Mdx
    ) {
        return Err(attachment_error(
            "attachment references belong to Markdown documents",
        ));
    }
    if normalized
        .split('/')
        .next()
        .is_some_and(|first| first.eq_ignore_ascii_case(PRIVATE_REFERENCE_PREFIX))
    {
        return Err(attachment_error(
            "Markdown documents inside the attachment reference namespace are not supported",
        ));
    }
    Ok(normalized)
}

fn reference_markdown(record: &AttachmentRecord) -> String {
    let display = record
        .display_name
        .replace(['[', ']'], "(")
        .replace(['\r', '\n'], " ");
    let target = match record.classification.as_str() {
        "private" => format!("{PRIVATE_REFERENCE_PREFIX}/{}", record.id),
        _ => encode_markdown_path(&record.storage_reference),
    };
    format!("![{display}]({target})")
}

fn encode_markdown_path(path: &str) -> String {
    const ALLOWED: &str =
        "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789._~!$&'()*+,;=@%-";
    path.split('/')
        .map(|segment| {
            let mut encoded = String::new();
            for byte in segment.as_bytes() {
                let character = char::from(*byte);
                if character.is_ascii() && ALLOWED.contains(character) {
                    encoded.push(character);
                } else {
                    encoded.push_str(&format!("%{byte:02X}"));
                }
            }
            encoded
        })
        .collect::<Vec<_>>()
        .join("/")
}

pub(crate) fn media_type_for_name(name: &str) -> &'static str {
    let extension = Path::new(name)
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match extension.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "md" | "markdown" => "text/markdown",
        "mdx" => "text/plain",
        "txt" | "log" => "text/plain",
        "json" => "application/json",
        "csv" => "text/csv",
        "xml" => "application/xml",
        _ => "application/octet-stream",
    }
}

pub(crate) fn preview_kind(media_type: &str) -> AttachmentPreviewKind {
    match media_type {
        "image/png" | "image/jpeg" | "image/gif" | "image/webp" | "image/bmp" => {
            AttachmentPreviewKind::Image
        }
        "text/markdown" => AttachmentPreviewKind::Markdown,
        "text/plain" | "application/json" | "text/csv" | "application/xml" => {
            AttachmentPreviewKind::Text
        }
        _ => AttachmentPreviewKind::Unsupported,
    }
}

pub(crate) fn attachment_error(message: impl Into<String>) -> AppError {
    AppError::new(AppErrorCode::Attachment, message)
}

pub(crate) fn sensitive_error(message: impl Into<String>) -> AppError {
    AppError::new(AppErrorCode::SensitiveData, message)
}

pub(crate) fn ensure_not_quarantined(record: &AttachmentRecord) -> Result<(), AppError> {
    if record.quarantine_state == "quarantined" {
        return Err(sensitive_error(
            "the attachment is quarantined; preview, reference, export, and removal are blocked until it is purged",
        ));
    }
    Ok(())
}

pub(crate) fn categories_of(findings: &[SecretFinding]) -> String {
    findings
        .iter()
        .map(|finding| finding.category.as_str())
        .collect::<Vec<_>>()
        .join(",")
}

pub(crate) fn categories_option(findings: &[SecretFinding]) -> Option<String> {
    if findings.is_empty() {
        None
    } else {
        Some(categories_of(findings))
    }
}

fn database_lost() -> AppError {
    AppError::database()
}
