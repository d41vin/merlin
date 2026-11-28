use std::io::Read;
use std::path::{Path, PathBuf};

use serde::Serialize;
use uuid::Uuid;

use crate::db::backups::{DocsBackupRepository, DocsBaselineRecord};
use crate::db::edits::{
    BlockedSaveRecord, DocsEditRepository, DocsEditStateRecord, FileVersionRecord,
};
use crate::db::projects::ProjectsRepository;
use crate::db::{utc_timestamp, AppDatabase};
use crate::error::{AppError, AppErrorCode};
use crate::filesystem::atomic;
use crate::filesystem::confined;
use crate::filesystem::hash::{normalize_expected_hash, sha256_bytes, sha256_file};
use crate::filesystem::path::RegisteredRoot;
use crate::services::docs::{
    classify_markdown, file_kind, DocsEncoding, DocsFileKind, MarkdownFeature, MAX_DOCUMENT_BYTES,
};
use crate::services::projects::{DocsRootKind, DocsRootStatus, ProjectService};

const MAX_VERSIONS: usize = 30;
const VERSIONS_DIRECTORY: &str = "versions";
const RECOVERY_DIRECTORY: &str = "recovery";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DocsActiveSide {
    Repository,
    Backup,
    ProjectStore,
}

impl DocsActiveSide {
    pub(crate) fn parse(value: &str) -> Option<Self> {
        match value {
            "repository" => Some(Self::Repository),
            "backup" => Some(Self::Backup),
            "project_store" => Some(Self::ProjectStore),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Repository => "repository",
            Self::Backup => "backup",
            Self::ProjectStore => "project_store",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocsEditorDocument {
    pub project_id: String,
    pub relative_path: String,
    pub active_side: DocsActiveSide,
    pub source: String,
    pub content_hash: String,
    pub size_bytes: u64,
    pub encoding: DocsEncoding,
    pub features: Vec<MarkdownFeature>,
    pub baseline_hash: Option<String>,
    pub backup_pending: bool,
    pub blocked_save_count: usize,
    pub last_saved_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocsSaveResult {
    pub relative_path: String,
    pub active_side: DocsActiveSide,
    pub content_hash: String,
    pub saved_at: String,
    pub revision_created: bool,
    pub backup_pending: bool,
    pub baseline_hash: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocsFolderResult {
    pub relative_path: String,
    pub active_side: DocsActiveSide,
}

pub struct DocsEditService<'a> {
    database: &'a AppDatabase,
    projects: ProjectService<'a>,
    project_records: ProjectsRepository<'a>,
    backups: DocsBackupRepository<'a>,
    edits: DocsEditRepository<'a>,
}

impl<'a> DocsEditService<'a> {
    pub fn new(database: &'a AppDatabase) -> Self {
        Self {
            database,
            projects: ProjectService::new(database),
            project_records: ProjectsRepository::new(database),
            backups: DocsBackupRepository::new(database),
            edits: DocsEditRepository::new(database),
        }
    }

    pub fn open(
        &self,
        project_id: &str,
        relative_path: &str,
    ) -> Result<DocsEditorDocument, AppError> {
        let relative_path = confined::normalize_relative_path(relative_path)?;
        if file_kind(&relative_path) == DocsFileKind::File {
            return Err(invalid_edit(
                "only Markdown documents can be opened in the editor",
            ));
        }
        let context = self.context(project_id, None)?;
        let path = confined::confined_regular_file(&context.active.root, &relative_path)
            .map_err(map_open_error)?;
        let bytes = read_limited(&path)?;
        let source = String::from_utf8(bytes.clone())
            .map_err(|_| invalid_edit("document is not valid UTF-8"))?;
        let content_hash = sha256_bytes(&bytes);
        let baseline =
            self.backups
                .get_baseline(project_id, &context.docs_root_id, &relative_path)?;
        let baseline_hash = baseline_hash_for_side(baseline.as_ref(), context.active.side);
        let backup_pending = context.active.side != DocsActiveSide::ProjectStore
            && baseline_hash.as_deref() != Some(content_hash.as_str());
        let edit_state =
            self.edits
                .get_edit_state(project_id, &context.docs_root_id, &relative_path)?;
        let last_saved_at = edit_state
            .as_ref()
            .filter(|state| state.active_side == context.active.side.as_str())
            .map(|state| state.last_saved_at.clone());
        let blocked_save_count =
            self.edits
                .count_blocked_saves(project_id, &context.docs_root_id, &relative_path)?;
        Ok(DocsEditorDocument {
            project_id: project_id.to_owned(),
            relative_path,
            active_side: context.active.side,
            source,
            content_hash,
            size_bytes: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
            encoding: if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
                DocsEncoding::Utf8Bom
            } else {
                DocsEncoding::Utf8
            },
            features: classify_markdown(String::from_utf8_lossy(&bytes).as_ref()),
            baseline_hash,
            backup_pending,
            blocked_save_count,
            last_saved_at,
        })
    }

    pub fn save(
        &self,
        project_id: &str,
        relative_path: &str,
        side: DocsActiveSide,
        expected_hash: &str,
        source: &str,
    ) -> Result<DocsSaveResult, AppError> {
        let _operation = self.database.try_lock_docs_filesystem_operation()?;
        let relative_path = confined::normalize_relative_path(relative_path)?;
        if file_kind(&relative_path) == DocsFileKind::File {
            return Err(invalid_edit(
                "only Markdown documents can be saved from the editor",
            ));
        }
        if source.len() as u64 > MAX_DOCUMENT_BYTES {
            return Err(invalid_edit("document exceeds the supported editor size"));
        }
        let expected_hash = normalize_expected_hash(expected_hash)?;
        let context = match self.context(project_id, Some(side)) {
            Ok(context) => context,
            Err(error) if is_blockable(&error) => {
                self.preserve_blocked_save(
                    project_id,
                    &relative_path,
                    side,
                    &expected_hash,
                    None,
                    source,
                )?;
                return Err(blocked_save());
            }
            Err(error) => return Err(error),
        };
        let path = match confined::confined_regular_file(&context.active.root, &relative_path) {
            Ok(path) => path,
            Err(error) if is_blockable(&error) => {
                self.preserve_blocked_save(
                    project_id,
                    &relative_path,
                    side,
                    &expected_hash,
                    None,
                    source,
                )?;
                return Err(blocked_save());
            }
            Err(error) => return Err(error),
        };
        let current_bytes = match read_limited(&path) {
            Ok(bytes) => bytes,
            Err(_) => {
                self.preserve_blocked_save(
                    project_id,
                    &relative_path,
                    side,
                    &expected_hash,
                    None,
                    source,
                )?;
                return Err(blocked_save());
            }
        };
        let current_hash = sha256_bytes(&current_bytes);
        if current_hash != expected_hash {
            self.preserve_blocked_save(
                project_id,
                &relative_path,
                side,
                &expected_hash,
                Some(&current_hash),
                source,
            )?;
            return Err(blocked_save());
        }
        let normalized_source = normalize_source_line_endings(&current_bytes, source)?;
        let new_hash = sha256_bytes(normalized_source.as_bytes());
        let baseline =
            self.backups
                .get_baseline(project_id, &context.docs_root_id, &relative_path)?;
        let baseline_hash = baseline_hash_for_side(baseline.as_ref(), side);
        let timestamp = utc_timestamp()?;
        if new_hash == current_hash {
            let backup_pending = self.update_edit_state(
                project_id,
                &context,
                &relative_path,
                &new_hash,
                baseline_hash.as_deref(),
                &timestamp,
            )?;
            return Ok(DocsSaveResult {
                relative_path,
                active_side: side,
                content_hash: new_hash,
                saved_at: timestamp,
                revision_created: false,
                backup_pending,
                baseline_hash,
            });
        }

        let revision_created = self.store_version(
            project_id,
            &context,
            &relative_path,
            side,
            &current_hash,
            &current_bytes,
            "save",
            &timestamp,
        )?;
        let staging = confined::stage_bytes(&path, normalized_source.as_bytes())?;
        if sha256_file(&path)? != expected_hash {
            let _ = std::fs::remove_file(&staging);
            self.preserve_blocked_save(
                project_id,
                &relative_path,
                side,
                &expected_hash,
                None,
                source,
            )?;
            return Err(blocked_save());
        }
        if let Err(error) = atomic::replace_file(&staging, &path) {
            let _ = std::fs::remove_file(&staging);
            return Err(error);
        }
        if sha256_file(&path)? != new_hash {
            self.preserve_blocked_save(
                project_id,
                &relative_path,
                side,
                &expected_hash,
                Some(&new_hash),
                source,
            )?;
            return Err(blocked_save());
        }
        let backup_pending = self.update_edit_state(
            project_id,
            &context,
            &relative_path,
            &new_hash,
            baseline_hash.as_deref(),
            &timestamp,
        )?;
        self.prune_versions(
            project_id,
            &context.docs_root_id,
            &relative_path,
            side,
            &context.project_store_path,
        )?;
        Ok(DocsSaveResult {
            relative_path,
            active_side: side,
            content_hash: new_hash,
            saved_at: timestamp,
            revision_created,
            backup_pending,
            baseline_hash,
        })
    }

    pub fn create_file(
        &self,
        project_id: &str,
        relative_path: &str,
        source: &str,
    ) -> Result<DocsSaveResult, AppError> {
        let _operation = self.database.try_lock_docs_filesystem_operation()?;
        let relative_path = confined::normalize_relative_path(relative_path)?;
        if file_kind(&relative_path) == DocsFileKind::File {
            return Err(invalid_edit(
                "only Markdown documents can be created from the editor",
            ));
        }
        if source.len() as u64 > MAX_DOCUMENT_BYTES {
            return Err(invalid_edit("document exceeds the supported editor size"));
        }
        let context = self.context(project_id, None)?;
        let destination =
            confined::destination_in_root(context.active.root.path(), &relative_path)?;
        match std::fs::symlink_metadata(&destination) {
            Ok(_) => return Err(AppError::conflict("document already exists")),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(AppError::io("inspect an editor destination", &error));
            }
        }
        let timestamp = utc_timestamp()?;
        let new_hash = sha256_bytes(source.as_bytes());
        let revision_created = self.store_version(
            project_id,
            &context,
            &relative_path,
            context.active.side,
            &new_hash,
            source.as_bytes(),
            "create",
            &timestamp,
        )?;
        let staging = confined::stage_bytes(&destination, source.as_bytes())?;
        if let Err(error) = atomic::publish_new_file(&staging, &destination) {
            let _ = std::fs::remove_file(&staging);
            return Err(error);
        }
        if sha256_file(&destination)? != new_hash {
            return Err(AppError::new(
                AppErrorCode::RecoveryRequired,
                "created document did not verify after publication",
            ));
        }
        let baseline =
            self.backups
                .get_baseline(project_id, &context.docs_root_id, &relative_path)?;
        let baseline_hash = baseline_hash_for_side(baseline.as_ref(), context.active.side);
        let backup_pending = self.update_edit_state(
            project_id,
            &context,
            &relative_path,
            &new_hash,
            baseline_hash.as_deref(),
            &timestamp,
        )?;
        self.prune_versions(
            project_id,
            &context.docs_root_id,
            &relative_path,
            context.active.side,
            &context.project_store_path,
        )?;
        Ok(DocsSaveResult {
            relative_path,
            active_side: context.active.side,
            content_hash: new_hash,
            saved_at: timestamp,
            revision_created,
            backup_pending,
            baseline_hash,
        })
    }

    pub fn create_folder(
        &self,
        project_id: &str,
        relative_path: &str,
    ) -> Result<DocsFolderResult, AppError> {
        let _operation = self.database.try_lock_docs_filesystem_operation()?;
        let relative_path = confined::normalize_relative_path(relative_path)?;
        let context = self.context(project_id, None)?;
        create_plain_directory(context.active.root.path(), &relative_path)?;
        Ok(DocsFolderResult {
            relative_path,
            active_side: context.active.side,
        })
    }

    pub fn set_version_pinned(&self, version_id: &str, pinned: bool) -> Result<(), AppError> {
        self.edits.set_version_pinned(version_id, pinned)
    }

    #[allow(clippy::too_many_arguments)]
    fn store_version(
        &self,
        project_id: &str,
        context: &EditContext,
        relative_path: &str,
        side: DocsActiveSide,
        content_hash: &str,
        bytes: &[u8],
        reason: &str,
        timestamp: &str,
    ) -> Result<bool, AppError> {
        let version_directory = confined::ensure_directory_chain(
            &context.project_store_path,
            &[VERSIONS_DIRECTORY, &context.docs_root_id],
        )?;
        let destination = version_directory.join(content_hash);
        match std::fs::symlink_metadata(&destination) {
            Ok(metadata) => {
                if confined::is_link_like(&metadata) || !metadata.is_file() {
                    return Err(AppError::new(
                        AppErrorCode::PathOutsideRoot,
                        "revision storage path is not a plain file",
                    ));
                }
                if sha256_file(&destination)? != content_hash {
                    return Err(AppError::conflict(
                        "content-addressed revision storage contains an unexpected file",
                    ));
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let staging = confined::stage_bytes(&destination, bytes)?;
                if let Err(error) = atomic::publish_new_file(&staging, &destination) {
                    let _ = std::fs::remove_file(&staging);
                    if sha256_file(&destination).ok().as_deref() != Some(content_hash) {
                        return Err(error);
                    }
                }
                if sha256_file(&destination)? != content_hash {
                    return Err(AppError::new(
                        AppErrorCode::RecoveryRequired,
                        "revision storage did not verify after publication",
                    ));
                }
            }
            Err(error) => {
                return Err(AppError::io("inspect revision storage", &error));
            }
        }
        let existing = self.edits.list_versions(
            project_id,
            &context.docs_root_id,
            relative_path,
            side.as_str(),
        )?;
        let deduplicated = existing
            .iter()
            .any(|version| version.content_hash == content_hash);
        let storage_reference = format!(
            "{VERSIONS_DIRECTORY}/{}/{}",
            context.docs_root_id, content_hash
        );
        self.edits.upsert_version(&FileVersionRecord {
            id: Uuid::new_v4().to_string(),
            project_id: project_id.to_owned(),
            docs_root_id: context.docs_root_id.clone(),
            relative_path: relative_path.to_owned(),
            side: side.as_str().to_owned(),
            content_hash: content_hash.to_owned(),
            storage_reference,
            size_bytes: i64::try_from(bytes.len()).unwrap_or(i64::MAX),
            reason: reason.to_owned(),
            pinned: false,
            sequence: 0,
            created_at: timestamp.to_owned(),
        })?;
        Ok(!deduplicated)
    }

    fn update_edit_state(
        &self,
        project_id: &str,
        context: &EditContext,
        relative_path: &str,
        active_hash: &str,
        baseline_hash: Option<&str>,
        timestamp: &str,
    ) -> Result<bool, AppError> {
        let pending = context.active.side != DocsActiveSide::ProjectStore
            && baseline_hash != Some(active_hash);
        self.edits.upsert_edit_state(&DocsEditStateRecord {
            docs_root_id: context.docs_root_id.clone(),
            project_id: project_id.to_owned(),
            relative_path: relative_path.to_owned(),
            active_side: context.active.side.as_str().to_owned(),
            active_hash: active_hash.to_owned(),
            baseline_hash: baseline_hash.map(str::to_owned),
            pending,
            last_saved_at: timestamp.to_owned(),
            updated_at: timestamp.to_owned(),
        })?;
        Ok(pending)
    }

    fn preserve_blocked_save(
        &self,
        project_id: &str,
        relative_path: &str,
        side: DocsActiveSide,
        expected_hash: &str,
        observed_hash: Option<&str>,
        source: &str,
    ) -> Result<(), AppError> {
        let project = self.projects.get_project(project_id)?;
        let docs_root = self
            .project_records
            .get_docs_root(project_id)?
            .ok_or_else(|| invalid_edit("Docs root is not configured"))?;
        let project_store = self.projects.ensure_project_store(project_id)?;
        let buffer_hash = sha256_bytes(source.as_bytes());
        let recovery_directory =
            confined::ensure_directory_chain(&project_store, &[RECOVERY_DIRECTORY, &docs_root.id])?;
        let destination = recovery_directory.join(&buffer_hash);
        match std::fs::symlink_metadata(&destination) {
            Ok(metadata) => {
                if confined::is_link_like(&metadata) || !metadata.is_file() {
                    return Err(AppError::new(
                        AppErrorCode::PathOutsideRoot,
                        "recovery storage path is not a plain file",
                    ));
                }
                if sha256_file(&destination)? != buffer_hash {
                    return Err(AppError::new(
                        AppErrorCode::RecoveryRequired,
                        "recovery storage contains an unexpected file",
                    ));
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let staging = confined::stage_bytes(&destination, source.as_bytes())?;
                if let Err(error) = atomic::publish_new_file(&staging, &destination) {
                    let _ = std::fs::remove_file(&staging);
                    if sha256_file(&destination).ok().as_deref() != Some(buffer_hash.as_str()) {
                        return Err(error);
                    }
                }
            }
            Err(error) => {
                return Err(AppError::io("inspect recovery storage", &error));
            }
        }
        let timestamp = utc_timestamp()?;
        self.edits.insert_blocked_save(&BlockedSaveRecord {
            id: Uuid::new_v4().to_string(),
            project_id: project.id,
            docs_root_id: docs_root.id.clone(),
            relative_path: relative_path.to_owned(),
            side: side.as_str().to_owned(),
            expected_hash: expected_hash.to_owned(),
            observed_hash: observed_hash.map(str::to_owned),
            buffer_hash: buffer_hash.clone(),
            buffer_reference: format!("{RECOVERY_DIRECTORY}/{}/{}", docs_root.id, buffer_hash),
            state: "blocked".to_owned(),
            created_at: timestamp.clone(),
            updated_at: timestamp,
        })?;
        Ok(())
    }

    fn prune_versions(
        &self,
        project_id: &str,
        docs_root_id: &str,
        relative_path: &str,
        side: DocsActiveSide,
        project_store: &Path,
    ) -> Result<(), AppError> {
        let removed = self.edits.prune_versions(
            project_id,
            docs_root_id,
            relative_path,
            side.as_str(),
            MAX_VERSIONS,
        )?;
        for reference in removed {
            if self.edits.count_storage_references(&reference)? > 0 {
                continue;
            }
            let path = project_store.join(&reference);
            if !path.starts_with(project_store) {
                continue;
            }
            match std::fs::symlink_metadata(&path) {
                Ok(metadata) if !confined::is_link_like(&metadata) && metadata.is_file() => {
                    let _ = std::fs::remove_file(&path);
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn context(
        &self,
        project_id: &str,
        requested_side: Option<DocsActiveSide>,
    ) -> Result<EditContext, AppError> {
        let project = self.projects.get_project(project_id)?;
        let docs_root = self
            .project_records
            .get_docs_root(project_id)?
            .ok_or_else(|| invalid_edit("Docs root is not configured"))?;
        let stored_status =
            DocsRootStatus::parse(&docs_root.status).ok_or_else(AppError::database)?;
        if stored_status != DocsRootStatus::Active {
            return Err(invalid_edit("Docs root is not configured"));
        }
        let kind = DocsRootKind::parse(&docs_root.root_kind).ok_or_else(AppError::database)?;
        let project_store_path = PathBuf::from(&project.project_store_path);
        if kind == DocsRootKind::ProjectStore {
            if requested_side.is_some_and(|side| side != DocsActiveSide::ProjectStore) {
                return Err(invalid_edit("this project has no repository copy to edit"));
            }
            let docs_root_summary = project
                .docs_root
                .as_ref()
                .ok_or_else(|| invalid_edit("Docs root is not configured"))?;
            let root = RegisteredRoot::register(Path::new(&docs_root_summary.path))
                .map_err(|_| unavailable_copy())?;
            return Ok(EditContext {
                docs_root_id: docs_root.id,
                active: ActiveCopy {
                    side: DocsActiveSide::ProjectStore,
                    root,
                },
                project_store_path,
            });
        }

        let backup_state = self.backups.get_state(project_id, &docs_root.id)?;
        let backup_enrolled = backup_state
            .as_ref()
            .is_some_and(|state| state.state != "deferred");
        let repository_available = project
            .docs_root
            .as_ref()
            .is_some_and(|root| root.available);
        let backup_path = project_store_path.join("docs");
        let backup_available =
            backup_enrolled && confined::ensure_plain_directory(&backup_path).is_ok();
        let choose_repository = || -> Result<EditContext, AppError> {
            if !repository_available {
                return Err(unavailable_copy());
            }
            let docs_root_summary = project
                .docs_root
                .as_ref()
                .ok_or_else(|| invalid_edit("Docs root is not configured"))?;
            let root = RegisteredRoot::register(Path::new(&docs_root_summary.path))
                .map_err(|_| unavailable_copy())?;
            Ok(EditContext {
                docs_root_id: docs_root.id.clone(),
                active: ActiveCopy {
                    side: DocsActiveSide::Repository,
                    root,
                },
                project_store_path: project_store_path.clone(),
            })
        };
        let choose_backup = || -> Result<EditContext, AppError> {
            if !backup_available {
                return Err(unavailable_copy());
            }
            let root = RegisteredRoot::register(&backup_path).map_err(|_| unavailable_copy())?;
            Ok(EditContext {
                docs_root_id: docs_root.id.clone(),
                active: ActiveCopy {
                    side: DocsActiveSide::Backup,
                    root,
                },
                project_store_path: project_store_path.clone(),
            })
        };
        if !backup_enrolled {
            return Err(invalid_edit(
                "create a Project Store backup before editing this repository's documents",
            ));
        }
        match requested_side {
            Some(DocsActiveSide::Repository) => choose_repository(),
            Some(DocsActiveSide::Backup) => choose_backup(),
            Some(DocsActiveSide::ProjectStore) => Err(invalid_edit(
                "this repository project does not use the Project Store as its active copy",
            )),
            None if repository_available => choose_repository(),
            None => choose_backup(),
        }
    }
}

struct EditContext {
    docs_root_id: String,
    active: ActiveCopy,
    project_store_path: PathBuf,
}

struct ActiveCopy {
    side: DocsActiveSide,
    root: RegisteredRoot,
}

fn baseline_hash_for_side(
    baseline: Option<&DocsBaselineRecord>,
    side: DocsActiveSide,
) -> Option<String> {
    baseline.and_then(|baseline| match side {
        DocsActiveSide::Repository => Some(baseline.repository_hash.clone()),
        DocsActiveSide::Backup => Some(baseline.backup_hash.clone()),
        DocsActiveSide::ProjectStore => None,
    })
}

fn read_limited(path: &Path) -> Result<Vec<u8>, AppError> {
    let file = std::fs::File::open(path)
        .map_err(|error| AppError::io("open a document for editing", &error))?;
    let mut reader = file.take(MAX_DOCUMENT_BYTES.saturating_add(1));
    let mut bytes = Vec::new();
    reader
        .read_to_end(&mut bytes)
        .map_err(|error| AppError::io("read a document for editing", &error))?;
    if bytes.len() as u64 > MAX_DOCUMENT_BYTES {
        return Err(invalid_edit("document exceeds the supported editor size"));
    }
    Ok(bytes)
}

fn create_plain_directory(root: &Path, relative_path: &str) -> Result<PathBuf, AppError> {
    let parts: Vec<&str> = relative_path.split('/').collect();
    let parent = confined::ensure_directory_chain(root, &parts[..parts.len() - 1])?;
    let target = parent.join(parts[parts.len() - 1]);
    match std::fs::symlink_metadata(&target) {
        Ok(_) => return Err(AppError::conflict("folder already exists")),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(AppError::io("inspect a folder destination", &error)),
    }
    std::fs::create_dir(&target).map_err(|error| AppError::io("create a Docs folder", &error))?;
    let metadata = std::fs::symlink_metadata(&target)
        .map_err(|error| AppError::io("inspect a created Docs folder", &error))?;
    if confined::is_link_like(&metadata) || !metadata.is_dir() {
        return Err(AppError::new(
            AppErrorCode::PathOutsideRoot,
            "created Docs folder is not a plain directory",
        ));
    }
    Ok(target)
}

fn is_blockable(error: &AppError) -> bool {
    matches!(
        error.code,
        AppErrorCode::PathUnavailable | AppErrorCode::PathOutsideRoot | AppErrorCode::SaveBlocked
    )
}

fn map_open_error(error: AppError) -> AppError {
    if error.code == AppErrorCode::PathOutsideRoot {
        invalid_edit("document path is not a plain file inside the active copy")
    } else {
        error
    }
}

struct LineEndings {
    crlf: bool,
    bare_lf: bool,
    bare_cr: bool,
}

fn detect_line_endings(bytes: &[u8]) -> LineEndings {
    let mut endings = LineEndings {
        crlf: false,
        bare_lf: false,
        bare_cr: false,
    };
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'\r' {
            if bytes.get(index + 1) == Some(&b'\n') {
                endings.crlf = true;
                index += 2;
                continue;
            }
            endings.bare_cr = true;
        } else if bytes[index] == b'\n' {
            endings.bare_lf = true;
        }
        index += 1;
    }
    endings
}

/// A browser text area may normalize CRLF to LF. Preserve the source's uniform line-ending style
/// and refuse mixed endings rather than silently rewriting them. BOM and all other bytes are
/// untouched.
fn normalize_source_line_endings(current_bytes: &[u8], source: &str) -> Result<String, AppError> {
    let endings = detect_line_endings(current_bytes);
    if endings.bare_cr || (endings.crlf && endings.bare_lf) {
        return Err(invalid_edit(
            "this document has mixed line endings; the editor cannot preserve them, so the save was refused",
        ));
    }
    if endings.crlf {
        return Ok(convert_line_endings(source, "\r\n"));
    }
    Ok(convert_line_endings(source, "\n"))
}

fn convert_line_endings(source: &str, line_ending: &str) -> String {
    let mut normalized = String::with_capacity(source.len());
    let mut chars = source.chars().peekable();
    while let Some(character) = chars.next() {
        if character == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            normalized.push_str(line_ending);
        } else if character == '\n' {
            normalized.push_str(line_ending);
        } else {
            normalized.push(character);
        }
    }
    normalized
}

fn invalid_edit(message: impl Into<String>) -> AppError {
    AppError::new(AppErrorCode::DocsEdit, message)
}

fn blocked_save() -> AppError {
    AppError::new(
        AppErrorCode::SaveBlocked,
        "the active copy changed or became unavailable; the editor buffer was preserved and nothing was overwritten",
    )
}

fn unavailable_copy() -> AppError {
    AppError::new(
        AppErrorCode::PathUnavailable,
        "the active document copy is unavailable",
    )
}
