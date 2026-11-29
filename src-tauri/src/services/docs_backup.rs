use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

use serde::Serialize;
use uuid::Uuid;

use crate::db::backups::{
    DocsBackupFileRecord, DocsBackupRepository, DocsBackupStateRecord, DocsBaselineRecord,
};
use crate::db::edits::DocsEditRepository;
use crate::db::projects::ProjectsRepository;
use crate::db::{utc_timestamp, AppDatabase};
use crate::error::{AppError, AppErrorCode};
use crate::filesystem::atomic;
use crate::filesystem::hash::sha256_file;
use crate::filesystem::path::RegisteredRoot;
use crate::services::docs::{MAX_MANIFEST_ENTRIES, MAX_SCAN_DEPTH};
use crate::services::projects::{
    DocsRootKind, DocsRootStatus, DocsRootSummary, ProjectService, ProjectSummary,
};

const MAX_RELATIVE_PATH_LENGTH: usize = 1_024;
const GIT_DIRECTORY_NAME: &str = ".git";
const STAGING_PREFIX: &str = ".merlin-backup-";
const STAGING_SUFFIX: &str = ".staged";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DocsBackupState {
    NotCreated,
    StoreOnly,
    Deferred,
    Current,
    Stale,
    Unavailable,
    RecoveryRequired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StoredBackupState {
    Current,
    Stale,
    RecoveryRequired,
    Deferred,
}

impl StoredBackupState {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "current" => Some(Self::Current),
            "stale" => Some(Self::Stale),
            "recovery_required" => Some(Self::RecoveryRequired),
            "deferred" => Some(Self::Deferred),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Current => "current",
            Self::Stale => "stale",
            Self::RecoveryRequired => "recovery_required",
            Self::Deferred => "deferred",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BackupFileStatus {
    BackedUp,
    SourceMissing,
    BackupDivergent,
    Unreadable,
}

impl BackupFileStatus {
    fn as_str(self) -> &'static str {
        match self {
            Self::BackedUp => "backed_up",
            Self::SourceMissing => "source_missing",
            Self::BackupDivergent => "backup_divergent",
            Self::Unreadable => "unreadable",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocsBackupSummary {
    pub project_id: String,
    pub state: DocsBackupState,
    pub backup_root_path: String,
    pub backup_root_available: bool,
    pub docs_root_configured: bool,
    pub docs_root_changed: bool,
    pub repository_connected: bool,
    pub repository_backed: bool,
    pub repository_available: bool,
    pub file_count: usize,
    pub baseline_count: usize,
    pub missing_source_count: usize,
    pub divergent_count: usize,
    pub pending_edit_count: usize,
    pub enrolled_at: Option<String>,
    pub last_refreshed_at: Option<String>,
    pub last_verified_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocsBackupReport {
    pub summary: DocsBackupSummary,
    pub copied: usize,
    pub unchanged: usize,
    pub preserved: usize,
    pub missing: usize,
    pub skipped: usize,
}

/// Deterministic driver stops used by tests to exercise interrupted backup publication.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupInterruptionPoint {
    AfterStagingWrite,
    AfterPublishBeforeVerify,
    AfterVerifyBeforeCommit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocsBackupOutcome {
    Completed(Box<DocsBackupReport>),
    Interrupted(BackupInterruptionPoint),
}

pub struct DocsBackupService<'a> {
    database: &'a AppDatabase,
    projects: ProjectService<'a>,
    project_records: ProjectsRepository<'a>,
    backups: DocsBackupRepository<'a>,
    edits: DocsEditRepository<'a>,
}

impl<'a> DocsBackupService<'a> {
    pub fn new(database: &'a AppDatabase) -> Self {
        Self {
            database,
            projects: ProjectService::new(database),
            project_records: ProjectsRepository::new(database),
            backups: DocsBackupRepository::new(database),
            edits: DocsEditRepository::new(database),
        }
    }

    pub fn status(&self, project_id: &str) -> Result<DocsBackupSummary, AppError> {
        let context = self.context(project_id)?;
        self.summary_from_context(&context)
    }

    pub fn enroll(&self, project_id: &str) -> Result<DocsBackupReport, AppError> {
        match self.enroll_with_interruption(project_id, None)? {
            DocsBackupOutcome::Completed(report) => Ok(*report),
            DocsBackupOutcome::Interrupted(_) => Err(invalid_backup(
                "backup enrollment was interrupted before any baseline was recorded",
            )),
        }
    }

    pub fn enroll_with_interruption(
        &self,
        project_id: &str,
        interruption: Option<BackupInterruptionPoint>,
    ) -> Result<DocsBackupOutcome, AppError> {
        let _operation = self.database.try_lock_docs_filesystem_operation()?;
        let context = self.context(project_id)?;
        self.require_repository_root(&context)?;
        if !context.docs_root_available {
            return Err(invalid_backup(
                "the repository Docs root is unavailable; defer backup or retry when it is reachable",
            ));
        }
        let reset_metadata = match context.existing_state.as_ref() {
            None => false,
            Some(state) => {
                let stored =
                    StoredBackupState::parse(&state.state).ok_or_else(AppError::database)?;
                if stored == StoredBackupState::Deferred {
                    false
                } else if context.docs_root_changed {
                    true
                } else {
                    return Err(invalid_backup(
                        "a backup is already enrolled for this Docs root; refresh it instead",
                    ));
                }
            }
        };
        self.run_backup(&context, reset_metadata, interruption)
    }

    pub fn refresh(&self, project_id: &str) -> Result<DocsBackupReport, AppError> {
        match self.refresh_with_interruption(project_id, None)? {
            DocsBackupOutcome::Completed(report) => Ok(*report),
            DocsBackupOutcome::Interrupted(_) => Err(invalid_backup(
                "backup refresh was interrupted before any baseline was recorded",
            )),
        }
    }

    pub fn refresh_with_interruption(
        &self,
        project_id: &str,
        interruption: Option<BackupInterruptionPoint>,
    ) -> Result<DocsBackupOutcome, AppError> {
        let _operation = self.database.try_lock_docs_filesystem_operation()?;
        let context = self.context(project_id)?;
        self.require_repository_root(&context)?;
        if !context.docs_root_available {
            return Err(invalid_backup(
                "the repository Docs root is unavailable; the existing backup is retained",
            ));
        }
        let Some(state) = context.existing_state.as_ref() else {
            return Err(invalid_backup(
                "no backup is enrolled for this Docs root; create one first",
            ));
        };
        let stored = StoredBackupState::parse(&state.state).ok_or_else(AppError::database)?;
        if stored == StoredBackupState::Deferred {
            return Err(invalid_backup(
                "backup enrollment was deferred; create the backup instead of refreshing",
            ));
        }
        self.run_backup(&context, context.docs_root_changed, interruption)
    }

    pub fn defer(&self, project_id: &str) -> Result<DocsBackupSummary, AppError> {
        let _operation = self.database.try_lock_docs_filesystem_operation()?;
        let context = self.context(project_id)?;
        self.require_repository_root(&context)?;
        if !context.docs_root_configured {
            return Err(invalid_backup(
                "configure a Docs root before deferring backup",
            ));
        }
        if let Some(state) = context.existing_state.as_ref() {
            let stored = StoredBackupState::parse(&state.state).ok_or_else(AppError::database)?;
            if stored != StoredBackupState::Deferred {
                return Err(invalid_backup(
                    "a backup is already enrolled for this Docs root",
                ));
            }
        }
        let docs_root = context
            .docs_root
            .as_ref()
            .ok_or_else(|| invalid_backup("Docs root is not configured"))?;
        let timestamp = utc_timestamp()?;
        self.backups.set_deferred(
            &context.project.id,
            &docs_root.docs_root_id,
            &docs_root.relative_path,
            &timestamp,
        )?;
        self.status(project_id)
    }

    fn context(&self, project_id: &str) -> Result<BackupContext, AppError> {
        let project = self.projects.get_project(project_id)?;
        let docs_root = self.resolve_docs_root(project_id, project.docs_root.as_ref())?;
        let repository_connected = self.project_records.get_connection(project_id)?.is_some();
        let backup_root_path = Path::new(&project.project_store_path).join("docs");
        let existing_state = match docs_root.as_ref() {
            Some(root) => self.backups.get_state(&project.id, &root.docs_root_id)?,
            None => None,
        };
        let docs_root_changed = existing_state
            .as_ref()
            .zip(docs_root.as_ref())
            .is_some_and(|(state, root)| state.docs_root_relative_path != root.relative_path);
        let docs_root_configured = docs_root
            .as_ref()
            .is_some_and(|root| root.status != DocsRootStatus::Skipped);
        let docs_root_available = docs_root.as_ref().is_some_and(|root| root.available);
        Ok(BackupContext {
            project,
            docs_root,
            docs_root_configured,
            docs_root_available,
            repository_connected,
            backup_root_path,
            existing_state,
            docs_root_changed,
        })
    }

    fn resolve_docs_root(
        &self,
        project_id: &str,
        summary: Option<&DocsRootSummary>,
    ) -> Result<Option<ResolvedDocsRoot>, AppError> {
        let Some(summary) = summary else {
            return Ok(None);
        };
        let Some(root) = self.project_records.get_docs_root(project_id)? else {
            return Ok(None);
        };
        Ok(Some(ResolvedDocsRoot {
            docs_root_id: root.id,
            kind: DocsRootKind::parse(&root.root_kind).ok_or_else(AppError::database)?,
            relative_path: root.relative_path,
            status: DocsRootStatus::parse(&root.status).ok_or_else(AppError::database)?,
            path: PathBuf::from(&summary.path),
            available: summary.available,
        }))
    }

    fn require_repository_root(&self, context: &BackupContext) -> Result<(), AppError> {
        if !context.docs_root_configured {
            return Err(invalid_backup(
                "configure a repository Docs root before creating a backup",
            ));
        }
        let Some(docs_root) = context.docs_root.as_ref() else {
            return Err(invalid_backup(
                "configure a repository Docs root before creating a backup",
            ));
        };
        if docs_root.kind != DocsRootKind::Repository {
            return Err(invalid_backup(
                "store-only projects use the Merlin Project Store as their document home and have no repository backup",
            ));
        }
        Ok(())
    }

    fn summary_from_context(&self, context: &BackupContext) -> Result<DocsBackupSummary, AppError> {
        let docs_root = context.docs_root.as_ref();
        let docs_root_configured =
            docs_root.is_some_and(|root| root.status != DocsRootStatus::Skipped);
        let repository_backed = docs_root.is_some_and(|root| root.kind == DocsRootKind::Repository);
        let repository_available = docs_root.is_some_and(|root| root.available);
        let files = match (context.existing_state.as_ref(), docs_root) {
            (Some(_), Some(root)) => self
                .backups
                .list_files(&context.project.id, &root.docs_root_id)?,
            _ => Vec::new(),
        };
        let baselines = match (context.existing_state.as_ref(), docs_root) {
            (Some(_), Some(root)) => self
                .backups
                .list_baselines(&context.project.id, &root.docs_root_id)?,
            _ => Vec::new(),
        };
        let missing_source_count = files
            .iter()
            .filter(|file| file.status == BackupFileStatus::SourceMissing.as_str())
            .count();
        let divergent_count = files
            .iter()
            .filter(|file| {
                file.status == BackupFileStatus::BackupDivergent.as_str()
                    || file.status == BackupFileStatus::Unreadable.as_str()
            })
            .count();
        let baseline_count = baselines
            .iter()
            .filter(|baseline| baseline.state == StoredBackupState::Current.as_str())
            .count();
        let pending_edit_count = match (context.existing_state.as_ref(), docs_root) {
            (Some(_), Some(root)) => self
                .edits
                .count_pending_edits(&context.project.id, &root.docs_root_id)?,
            _ => 0,
        };

        let stored_state = context
            .existing_state
            .as_ref()
            .map(|state| StoredBackupState::parse(&state.state).ok_or_else(AppError::database))
            .transpose()?;
        let backup_root_available = std::fs::symlink_metadata(&context.backup_root_path)
            .map(|metadata| !is_link_like(&metadata) && metadata.is_dir())
            .unwrap_or(false);

        let mut state = if !repository_backed {
            if docs_root_configured {
                DocsBackupState::StoreOnly
            } else {
                DocsBackupState::NotCreated
            }
        } else if stored_state == Some(StoredBackupState::Deferred) {
            DocsBackupState::Deferred
        } else if !repository_available {
            if stored_state.is_some() {
                DocsBackupState::Unavailable
            } else {
                DocsBackupState::NotCreated
            }
        } else if stored_state.is_none() {
            DocsBackupState::NotCreated
        } else if context.docs_root_changed {
            DocsBackupState::RecoveryRequired
        } else {
            match stored_state.expect("checked above") {
                StoredBackupState::Deferred => DocsBackupState::Deferred,
                StoredBackupState::RecoveryRequired => DocsBackupState::RecoveryRequired,
                StoredBackupState::Stale => DocsBackupState::Stale,
                StoredBackupState::Current if divergent_count > 0 => {
                    DocsBackupState::RecoveryRequired
                }
                StoredBackupState::Current if missing_source_count > 0 => DocsBackupState::Stale,
                StoredBackupState::Current if pending_edit_count > 0 => DocsBackupState::Stale,
                StoredBackupState::Current => DocsBackupState::Current,
            }
        };
        if repository_backed
            && stored_state.is_some()
            && stored_state != Some(StoredBackupState::Deferred)
            && !backup_root_available
        {
            state = DocsBackupState::RecoveryRequired;
        }

        Ok(DocsBackupSummary {
            project_id: context.project.id.clone(),
            state,
            backup_root_path: path_string(&context.backup_root_path)?,
            backup_root_available,
            docs_root_configured,
            docs_root_changed: context.docs_root_changed,
            repository_connected: context.repository_connected,
            repository_backed,
            repository_available,
            file_count: files.len(),
            baseline_count,
            missing_source_count,
            divergent_count,
            pending_edit_count,
            enrolled_at: context
                .existing_state
                .as_ref()
                .and_then(|state| state.enrolled_at.clone()),
            last_refreshed_at: context
                .existing_state
                .as_ref()
                .and_then(|state| state.last_refreshed_at.clone()),
            last_verified_at: context
                .existing_state
                .as_ref()
                .and_then(|state| state.last_verified_at.clone()),
        })
    }

    fn run_backup(
        &self,
        context: &BackupContext,
        reset_metadata: bool,
        interruption: Option<BackupInterruptionPoint>,
    ) -> Result<DocsBackupOutcome, AppError> {
        let docs_root = context
            .docs_root
            .as_ref()
            .ok_or_else(|| invalid_backup("Docs root is not configured"))?;
        if docs_root.kind != DocsRootKind::Repository {
            return Err(invalid_backup(
                "store-only projects do not have a repository backup",
            ));
        }
        if !docs_root.available {
            return Err(invalid_backup("the repository Docs root is unavailable"));
        }
        let project_store = self.projects.ensure_project_store(&context.project.id)?;
        let backup_root_path = project_store.join("docs");
        ensure_existing_directory(&backup_root_path)?;
        let backup_root = RegisteredRoot::register(&backup_root_path)
            .map_err(|_| invalid_backup("the Project Store backup directory is unavailable"))?;
        let source_root = RegisteredRoot::register(&docs_root.path)
            .map_err(|_| invalid_backup("the repository Docs root is unavailable"))?;

        let mut source_scan = collect_source_files(&source_root)?;
        let existing_files = if reset_metadata {
            Vec::new()
        } else {
            self.backups
                .list_files(&context.project.id, &docs_root.docs_root_id)?
        };
        let existing_baselines = if reset_metadata {
            Vec::new()
        } else {
            self.backups
                .list_baselines(&context.project.id, &docs_root.docs_root_id)?
        };
        let file_map: BTreeMap<String, DocsBackupFileRecord> = existing_files
            .into_iter()
            .map(|file| (file.relative_path.clone(), file))
            .collect();
        let baseline_map: BTreeMap<String, DocsBaselineRecord> = existing_baselines
            .into_iter()
            .map(|baseline| (baseline.relative_path.clone(), baseline))
            .collect();
        let mut output_files: BTreeMap<String, DocsBackupFileRecord> = BTreeMap::new();
        let mut output_baselines: BTreeMap<String, DocsBaselineRecord> = BTreeMap::new();
        let timestamp = utc_timestamp()?;
        let mut copied = 0;
        let mut unchanged = 0;
        let mut preserved = 0;
        let mut missing = 0;

        source_scan
            .files
            .sort_by(|left, right| left.relative_path.cmp(&right.relative_path));
        for source in &source_scan.files {
            let outcome = process_source_file(
                &context.project.id,
                &docs_root.docs_root_id,
                &source_root,
                &backup_root,
                source,
                file_map.get(&source.relative_path),
                baseline_map.get(&source.relative_path),
                &timestamp,
                interruption,
            )?;
            match outcome {
                FileProcessOutcome::Interrupted(point) => {
                    return Ok(DocsBackupOutcome::Interrupted(point));
                }
                FileProcessOutcome::Processed(processed) => {
                    match processed.action {
                        FileAction::Copied => copied += 1,
                        FileAction::Unchanged => unchanged += 1,
                        FileAction::Preserved => preserved += 1,
                        FileAction::Missing => missing += 1,
                    }
                    output_files.insert(processed.file.relative_path.clone(), processed.file);
                    if let Some(baseline) = processed.baseline {
                        output_baselines.insert(baseline.relative_path.clone(), baseline);
                    }
                }
            }
        }

        // A baseline whose source file is no longer visible is ambiguous, not a deletion. Keep the
        // backup and its last verified hashes so a later reconciliation can compare both sides.
        let source_paths: BTreeSet<String> = source_scan
            .files
            .iter()
            .map(|file| file.relative_path.clone())
            .collect();
        for (relative_path, baseline) in &baseline_map {
            if source_paths.contains(relative_path) {
                continue;
            }
            let existing_file = file_map.get(relative_path);
            let file = missing_file_record(
                &context.project.id,
                &docs_root.docs_root_id,
                relative_path,
                existing_file,
                Some(baseline),
                &timestamp,
            );
            let stale_baseline =
                baseline_with_state(baseline, StoredBackupState::Stale, &timestamp, None);
            output_files.insert(relative_path.clone(), file);
            output_baselines.insert(relative_path.clone(), stale_baseline);
            missing += 1;
        }
        for (relative_path, file) in &file_map {
            if source_paths.contains(relative_path) || baseline_map.contains_key(relative_path) {
                continue;
            }
            let missing_record = missing_file_record(
                &context.project.id,
                &docs_root.docs_root_id,
                relative_path,
                Some(file),
                None,
                &timestamp,
            );
            output_files.insert(relative_path.clone(), missing_record);
            missing += 1;
        }

        let state = if output_files.values().any(|file| {
            file.status == BackupFileStatus::BackupDivergent.as_str()
                || file.status == BackupFileStatus::Unreadable.as_str()
        }) {
            StoredBackupState::RecoveryRequired
        } else if output_files
            .values()
            .any(|file| file.status == BackupFileStatus::SourceMissing.as_str())
            || output_baselines
                .values()
                .any(|baseline| baseline.state == StoredBackupState::Stale.as_str())
        {
            StoredBackupState::Stale
        } else {
            StoredBackupState::Current
        };

        let previous_state = context.existing_state.as_ref();
        let enrolled_at = if reset_metadata {
            Some(timestamp.clone())
        } else {
            previous_state
                .and_then(|state| state.enrolled_at.clone())
                .or_else(|| Some(timestamp.clone()))
        };
        let last_verified_at = if state == StoredBackupState::Current {
            Some(timestamp.clone())
        } else if reset_metadata {
            None
        } else {
            previous_state.and_then(|state| state.last_verified_at.clone())
        };
        let backup_state = DocsBackupStateRecord {
            docs_root_id: docs_root.docs_root_id.clone(),
            project_id: context.project.id.clone(),
            state: state.as_str().to_owned(),
            docs_root_relative_path: docs_root.relative_path.clone(),
            enrolled_at,
            last_refreshed_at: Some(timestamp.clone()),
            last_verified_at,
            updated_at: timestamp.clone(),
        };
        let files: Vec<DocsBackupFileRecord> = output_files.into_values().collect();
        let baselines: Vec<DocsBaselineRecord> = output_baselines.into_values().collect();
        self.backups
            .commit_snapshot(&backup_state, &files, &baselines)?;
        let summary = self.status(&context.project.id)?;
        Ok(DocsBackupOutcome::Completed(Box::new(DocsBackupReport {
            summary,
            copied,
            unchanged,
            preserved,
            missing,
            skipped: source_scan.skipped,
        })))
    }
}

struct BackupContext {
    project: ProjectSummary,
    docs_root: Option<ResolvedDocsRoot>,
    docs_root_configured: bool,
    docs_root_available: bool,
    repository_connected: bool,
    backup_root_path: PathBuf,
    existing_state: Option<DocsBackupStateRecord>,
    docs_root_changed: bool,
}

struct ResolvedDocsRoot {
    docs_root_id: String,
    kind: DocsRootKind,
    relative_path: String,
    status: DocsRootStatus,
    path: PathBuf,
    available: bool,
}

struct SourceFile {
    relative_path: String,
    size_bytes: u64,
}

struct SourceScan {
    files: Vec<SourceFile>,
    skipped: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FileAction {
    Copied,
    Unchanged,
    Preserved,
    Missing,
}

struct ProcessedFile {
    file: DocsBackupFileRecord,
    baseline: Option<DocsBaselineRecord>,
    action: FileAction,
}

enum FileProcessOutcome {
    Processed(Box<ProcessedFile>),
    Interrupted(BackupInterruptionPoint),
}

fn processed(file: ProcessedFile) -> FileProcessOutcome {
    FileProcessOutcome::Processed(Box::new(file))
}

enum ExistingDestination {
    Absent,
    Verified { hash: String },
    Preserve,
}

#[allow(clippy::too_many_arguments)]
fn process_source_file(
    project_id: &str,
    docs_root_id: &str,
    source_root: &RegisteredRoot,
    backup_root: &RegisteredRoot,
    source: &SourceFile,
    existing_file: Option<&DocsBackupFileRecord>,
    baseline: Option<&DocsBaselineRecord>,
    timestamp: &str,
    interruption: Option<BackupInterruptionPoint>,
) -> Result<FileProcessOutcome, AppError> {
    let source_path = match confined_source_file(source_root, &source.relative_path) {
        Ok(path) => path,
        Err(error) if error.code == AppErrorCode::PathUnavailable => {
            return Ok(processed(missing_source(
                project_id,
                docs_root_id,
                &source.relative_path,
                existing_file,
                baseline,
                timestamp,
            )));
        }
        Err(error) if error.code == AppErrorCode::PathOutsideRoot => {
            return Ok(processed(unreadable_file(
                project_id,
                docs_root_id,
                &source.relative_path,
                existing_file,
                baseline,
                None,
                Some(source.size_bytes),
                timestamp,
            )));
        }
        Err(error) => return Err(error),
    };
    let source_hash = match sha256_file(&source_path) {
        Ok(hash) => hash,
        Err(error) if error.code == AppErrorCode::PathUnavailable => {
            return Ok(processed(missing_source(
                project_id,
                docs_root_id,
                &source.relative_path,
                existing_file,
                baseline,
                timestamp,
            )));
        }
        Err(error) if error.code == AppErrorCode::Io => {
            return Ok(processed(unreadable_file(
                project_id,
                docs_root_id,
                &source.relative_path,
                existing_file,
                baseline,
                None,
                Some(source.size_bytes),
                timestamp,
            )));
        }
        Err(error) => return Err(error),
    };
    let destination = match destination_path(backup_root.path(), &source.relative_path) {
        Ok(path) => path,
        Err(error)
            if error.code == AppErrorCode::PathOutsideRoot
                || error.code == AppErrorCode::PathUnavailable =>
        {
            return Ok(processed(unreadable_file(
                project_id,
                docs_root_id,
                &source.relative_path,
                existing_file,
                baseline,
                Some(source_hash),
                Some(source.size_bytes),
                timestamp,
            )));
        }
        Err(error) => return Err(error),
    };
    let current_destination = existing_destination(&destination);
    let expected_backup_hash = baseline.map(|baseline| baseline.backup_hash.as_str());
    let action = match &current_destination {
        ExistingDestination::Absent => CopyAction::New,
        ExistingDestination::Verified { hash } if hash == &source_hash => CopyAction::None,
        ExistingDestination::Verified { hash } if expected_backup_hash == Some(hash.as_str()) => {
            CopyAction::Replace
        }
        ExistingDestination::Verified { .. } => CopyAction::Preserve,
        ExistingDestination::Preserve => CopyAction::Preserve,
    };

    match action {
        CopyAction::None => {
            let file = file_record(
                project_id,
                docs_root_id,
                &source.relative_path,
                Some(source_hash.clone()),
                Some(source_hash.clone()),
                Some(source.size_bytes),
                BackupFileStatus::BackedUp,
                existing_file,
                timestamp,
            );
            let baseline = baseline.with_current_hashes(
                project_id,
                docs_root_id,
                &source.relative_path,
                &source_hash,
                timestamp,
            );
            Ok(processed(ProcessedFile {
                file,
                baseline: Some(baseline),
                action: FileAction::Unchanged,
            }))
        }
        CopyAction::Preserve => Ok(processed(divergent_file(
            project_id,
            docs_root_id,
            &source.relative_path,
            source_hash,
            &current_destination,
            source.size_bytes,
            existing_file,
            baseline,
            timestamp,
        ))),
        CopyAction::New | CopyAction::Replace => {
            let staging = match stage_copy(&source_path, &destination, &source_hash) {
                Ok(staging) => staging,
                Err(error) if error.code == AppErrorCode::PathUnavailable => {
                    return Ok(processed(missing_source(
                        project_id,
                        docs_root_id,
                        &source.relative_path,
                        existing_file,
                        baseline,
                        timestamp,
                    )));
                }
                Err(error) if error.code == AppErrorCode::Conflict => {
                    return Ok(processed(unreadable_file(
                        project_id,
                        docs_root_id,
                        &source.relative_path,
                        existing_file,
                        baseline,
                        Some(source_hash),
                        Some(source.size_bytes),
                        timestamp,
                    )));
                }
                Err(error) => return Err(error),
            };
            if interruption == Some(BackupInterruptionPoint::AfterStagingWrite) {
                return Ok(FileProcessOutcome::Interrupted(
                    BackupInterruptionPoint::AfterStagingWrite,
                ));
            }

            let publish_result = match action {
                CopyAction::New => match existing_destination(&destination) {
                    ExistingDestination::Absent => atomic::publish_new_file(&staging, &destination),
                    ExistingDestination::Verified { hash } => {
                        let _ = std::fs::remove_file(&staging);
                        if hash == source_hash {
                            let file = file_record(
                                project_id,
                                docs_root_id,
                                &source.relative_path,
                                Some(source_hash.clone()),
                                Some(source_hash.clone()),
                                Some(source.size_bytes),
                                BackupFileStatus::BackedUp,
                                existing_file,
                                timestamp,
                            );
                            let baseline = baseline.with_current_hashes(
                                project_id,
                                docs_root_id,
                                &source.relative_path,
                                &source_hash,
                                timestamp,
                            );
                            return Ok(processed(ProcessedFile {
                                file,
                                baseline: Some(baseline),
                                action: FileAction::Unchanged,
                            }));
                        }
                        return Ok(processed(divergent_file(
                            project_id,
                            docs_root_id,
                            &source.relative_path,
                            source_hash,
                            &ExistingDestination::Verified { hash },
                            source.size_bytes,
                            existing_file,
                            baseline,
                            timestamp,
                        )));
                    }
                    ExistingDestination::Preserve => {
                        let _ = std::fs::remove_file(&staging);
                        return Ok(processed(divergent_file(
                            project_id,
                            docs_root_id,
                            &source.relative_path,
                            source_hash,
                            &ExistingDestination::Preserve,
                            source.size_bytes,
                            existing_file,
                            baseline,
                            timestamp,
                        )));
                    }
                },
                CopyAction::Replace => {
                    let current = existing_destination(&destination);
                    match &current {
                        ExistingDestination::Verified { hash }
                            if expected_backup_hash == Some(hash.as_str()) => {}
                        _ => {
                            let _ = std::fs::remove_file(&staging);
                            return Ok(processed(divergent_file(
                                project_id,
                                docs_root_id,
                                &source.relative_path,
                                source_hash,
                                &current,
                                source.size_bytes,
                                existing_file,
                                baseline,
                                timestamp,
                            )));
                        }
                    }
                    atomic::replace_file(&staging, &destination)
                }
                CopyAction::None | CopyAction::Preserve => unreachable!(),
            };
            if let Err(error) = publish_result {
                let _ = std::fs::remove_file(&staging);
                return Err(error);
            }
            if interruption == Some(BackupInterruptionPoint::AfterPublishBeforeVerify) {
                return Ok(FileProcessOutcome::Interrupted(
                    BackupInterruptionPoint::AfterPublishBeforeVerify,
                ));
            }
            let verified_hash = match sha256_file(&destination) {
                Ok(hash) if hash == source_hash => hash,
                _ => {
                    return Ok(processed(unreadable_file(
                        project_id,
                        docs_root_id,
                        &source.relative_path,
                        existing_file,
                        baseline,
                        Some(source_hash),
                        Some(source.size_bytes),
                        timestamp,
                    )));
                }
            };
            if interruption == Some(BackupInterruptionPoint::AfterVerifyBeforeCommit) {
                return Ok(FileProcessOutcome::Interrupted(
                    BackupInterruptionPoint::AfterVerifyBeforeCommit,
                ));
            }
            let file = file_record(
                project_id,
                docs_root_id,
                &source.relative_path,
                Some(source_hash.clone()),
                Some(verified_hash.clone()),
                Some(source.size_bytes),
                BackupFileStatus::BackedUp,
                existing_file,
                timestamp,
            );
            let baseline = baseline.with_current_hashes(
                project_id,
                docs_root_id,
                &source.relative_path,
                &verified_hash,
                timestamp,
            );
            Ok(processed(ProcessedFile {
                file,
                baseline: Some(baseline),
                action: FileAction::Copied,
            }))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CopyAction {
    None,
    New,
    Replace,
    Preserve,
}

fn missing_source(
    project_id: &str,
    docs_root_id: &str,
    relative_path: &str,
    existing_file: Option<&DocsBackupFileRecord>,
    baseline: Option<&DocsBaselineRecord>,
    timestamp: &str,
) -> ProcessedFile {
    let file = missing_file_record(
        project_id,
        docs_root_id,
        relative_path,
        existing_file,
        baseline,
        timestamp,
    );
    let baseline = baseline
        .map(|baseline| baseline_with_state(baseline, StoredBackupState::Stale, timestamp, None));
    ProcessedFile {
        file,
        baseline,
        action: FileAction::Missing,
    }
}

#[allow(clippy::too_many_arguments)]
fn divergent_file(
    project_id: &str,
    docs_root_id: &str,
    relative_path: &str,
    source_hash: String,
    destination: &ExistingDestination,
    source_size: u64,
    existing_file: Option<&DocsBackupFileRecord>,
    baseline: Option<&DocsBaselineRecord>,
    timestamp: &str,
) -> ProcessedFile {
    let backup_hash = match destination {
        ExistingDestination::Verified { hash } => Some(hash.clone()),
        _ => existing_file.and_then(|file| file.backup_hash.clone()),
    };
    let file = file_record(
        project_id,
        docs_root_id,
        relative_path,
        Some(source_hash),
        backup_hash,
        Some(source_size),
        BackupFileStatus::BackupDivergent,
        existing_file,
        timestamp,
    );
    let baseline = baseline.map(|baseline| {
        baseline_with_state(
            baseline,
            StoredBackupState::RecoveryRequired,
            timestamp,
            None,
        )
    });
    ProcessedFile {
        file,
        baseline,
        action: FileAction::Preserved,
    }
}

#[allow(clippy::too_many_arguments)]
fn unreadable_file(
    project_id: &str,
    docs_root_id: &str,
    relative_path: &str,
    existing_file: Option<&DocsBackupFileRecord>,
    baseline: Option<&DocsBaselineRecord>,
    source_hash: Option<String>,
    size_bytes: Option<u64>,
    timestamp: &str,
) -> ProcessedFile {
    let file = file_record(
        project_id,
        docs_root_id,
        relative_path,
        source_hash,
        existing_file.and_then(|file| file.backup_hash.clone()),
        size_bytes,
        BackupFileStatus::Unreadable,
        existing_file,
        timestamp,
    );
    let baseline = baseline.map(|baseline| {
        baseline_with_state(
            baseline,
            StoredBackupState::RecoveryRequired,
            timestamp,
            None,
        )
    });
    ProcessedFile {
        file,
        baseline,
        action: FileAction::Preserved,
    }
}

fn missing_file_record(
    project_id: &str,
    docs_root_id: &str,
    relative_path: &str,
    existing_file: Option<&DocsBackupFileRecord>,
    baseline: Option<&DocsBaselineRecord>,
    timestamp: &str,
) -> DocsBackupFileRecord {
    let backup_hash = existing_file
        .and_then(|file| file.backup_hash.clone())
        .or_else(|| baseline.map(|baseline| baseline.backup_hash.clone()));
    let size_bytes = existing_file
        .map(|file| u64::try_from(file.size_bytes).unwrap_or(0))
        .unwrap_or(0);
    file_record(
        project_id,
        docs_root_id,
        relative_path,
        None,
        backup_hash,
        Some(size_bytes),
        BackupFileStatus::SourceMissing,
        existing_file,
        timestamp,
    )
}

#[allow(clippy::too_many_arguments)]
fn file_record(
    project_id: &str,
    docs_root_id: &str,
    relative_path: &str,
    source_hash: Option<String>,
    backup_hash: Option<String>,
    size_bytes: Option<u64>,
    status: BackupFileStatus,
    existing_file: Option<&DocsBackupFileRecord>,
    timestamp: &str,
) -> DocsBackupFileRecord {
    let id = existing_file
        .map(|file| file.id.clone())
        .unwrap_or_else(DocsBackupFileRecord::new_id);
    let size_bytes = size_bytes
        .or_else(|| existing_file.and_then(|file| u64::try_from(file.size_bytes).ok()))
        .unwrap_or(0);
    let backed_up_at = if status == BackupFileStatus::BackedUp {
        Some(
            existing_file
                .and_then(|file| file.backed_up_at.clone())
                .unwrap_or_else(|| timestamp.to_owned()),
        )
    } else {
        existing_file.and_then(|file| file.backed_up_at.clone())
    };
    DocsBackupFileRecord::new(
        id,
        project_id,
        docs_root_id,
        relative_path.to_owned(),
        source_hash,
        backup_hash,
        size_bytes,
        status.as_str(),
        backed_up_at,
        timestamp,
    )
}

trait BaselineExt {
    fn with_current_hashes(
        &self,
        project_id: &str,
        docs_root_id: &str,
        relative_path: &str,
        hash: &str,
        timestamp: &str,
    ) -> DocsBaselineRecord;
}

impl BaselineExt for Option<&DocsBaselineRecord> {
    fn with_current_hashes(
        &self,
        project_id: &str,
        docs_root_id: &str,
        relative_path: &str,
        hash: &str,
        timestamp: &str,
    ) -> DocsBaselineRecord {
        match self {
            Some(baseline) if baseline.repository_hash == hash && baseline.backup_hash == hash => {
                baseline_with_state(
                    baseline,
                    StoredBackupState::Current,
                    timestamp,
                    Some(baseline.recorded_at.clone()),
                )
            }
            Some(baseline) => baseline_with_hashes(
                baseline,
                hash,
                hash,
                StoredBackupState::Current,
                timestamp,
                timestamp,
            ),
            None => DocsBaselineRecord {
                id: DocsBaselineRecord::new_id(),
                project_id: project_id.to_owned(),
                docs_root_id: docs_root_id.to_owned(),
                relative_path: relative_path.to_owned(),
                repository_hash: hash.to_owned(),
                backup_hash: hash.to_owned(),
                repository_head: None,
                repository_branch: None,
                state: StoredBackupState::Current.as_str().to_owned(),
                recorded_at: timestamp.to_owned(),
                updated_at: timestamp.to_owned(),
            },
        }
    }
}

fn baseline_with_state(
    baseline: &DocsBaselineRecord,
    state: StoredBackupState,
    timestamp: &str,
    recorded_at: Option<String>,
) -> DocsBaselineRecord {
    DocsBaselineRecord {
        id: baseline.id.clone(),
        project_id: baseline.project_id.clone(),
        docs_root_id: baseline.docs_root_id.clone(),
        relative_path: baseline.relative_path.clone(),
        repository_hash: baseline.repository_hash.clone(),
        backup_hash: baseline.backup_hash.clone(),
        repository_head: baseline.repository_head.clone(),
        repository_branch: baseline.repository_branch.clone(),
        state: state.as_str().to_owned(),
        recorded_at: recorded_at.unwrap_or_else(|| baseline.recorded_at.clone()),
        updated_at: timestamp.to_owned(),
    }
}

fn baseline_with_hashes(
    baseline: &DocsBaselineRecord,
    repository_hash: &str,
    backup_hash: &str,
    state: StoredBackupState,
    recorded_at: &str,
    timestamp: &str,
) -> DocsBaselineRecord {
    DocsBaselineRecord {
        id: baseline.id.clone(),
        project_id: baseline.project_id.clone(),
        docs_root_id: baseline.docs_root_id.clone(),
        relative_path: baseline.relative_path.clone(),
        repository_hash: repository_hash.to_owned(),
        backup_hash: backup_hash.to_owned(),
        repository_head: baseline.repository_head.clone(),
        repository_branch: baseline.repository_branch.clone(),
        state: state.as_str().to_owned(),
        recorded_at: recorded_at.to_owned(),
        updated_at: timestamp.to_owned(),
    }
}

fn collect_source_files(root: &RegisteredRoot) -> Result<SourceScan, AppError> {
    let mut scan = SourceScan {
        files: Vec::new(),
        skipped: 0,
    };
    collect_directory(root.path(), "", 0, &mut scan)?;
    Ok(scan)
}

fn collect_directory(
    directory: &Path,
    relative_prefix: &str,
    depth: usize,
    scan: &mut SourceScan,
) -> Result<(), AppError> {
    let entries = std::fs::read_dir(directory)
        .map_err(|_| invalid_backup("the Docs tree could not be read"))?;
    let mut children = Vec::new();
    for entry in entries {
        children.push(entry.map_err(|_| invalid_backup("the Docs tree could not be read"))?);
    }
    children.sort_by_key(|entry| entry.file_name().to_string_lossy().to_lowercase());

    for child in children {
        let name = child
            .file_name()
            .to_str()
            .map(str::to_owned)
            .ok_or_else(|| invalid_backup("the Docs tree contains a non-Unicode file name"))?;
        if crate::filesystem::confined::is_internal_auxiliary_name(&name) {
            continue;
        }
        let relative_path = if relative_prefix.is_empty() {
            name.clone()
        } else {
            format!("{relative_prefix}/{name}")
        };
        let metadata = std::fs::symlink_metadata(child.path())
            .map_err(|_| invalid_backup("a Docs tree entry could not be inspected"))?;
        if is_link_like(&metadata) {
            push_skipped(scan)?;
            continue;
        }
        let file_type = metadata.file_type();
        if file_type.is_dir() {
            if name.eq_ignore_ascii_case(GIT_DIRECTORY_NAME) {
                continue;
            }
            if depth >= MAX_SCAN_DEPTH {
                return Err(invalid_backup(
                    "the Docs tree is deeper than the supported backup limit",
                ));
            }
            collect_directory(&child.path(), &relative_path, depth + 1, scan)?;
            continue;
        }
        if !file_type.is_file() {
            push_skipped(scan)?;
            continue;
        }
        if scan.files.len() + scan.skipped >= MAX_MANIFEST_ENTRIES {
            return Err(invalid_backup(
                "the Docs tree exceeds the supported backup entry limit",
            ));
        }
        scan.files.push(SourceFile {
            relative_path,
            size_bytes: metadata.len(),
        });
    }
    Ok(())
}

fn push_skipped(scan: &mut SourceScan) -> Result<(), AppError> {
    if scan.files.len() + scan.skipped >= MAX_MANIFEST_ENTRIES {
        return Err(invalid_backup(
            "the Docs tree exceeds the supported backup entry limit",
        ));
    }
    scan.skipped += 1;
    Ok(())
}

fn confined_source_file(root: &RegisteredRoot, relative_path: &str) -> Result<PathBuf, AppError> {
    validate_relative_path(relative_path)?;
    if has_link_component(root.path(), relative_path) {
        return Err(AppError::new(
            AppErrorCode::PathOutsideRoot,
            "Docs source path crosses a symbolic link or junction",
        ));
    }
    root.resolve_existing_file(Path::new(relative_path))
}

fn destination_path(root: &Path, relative_path: &str) -> Result<PathBuf, AppError> {
    validate_relative_path(relative_path)?;
    let path = Path::new(relative_path);
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| invalid_backup("a Docs file name is not valid Unicode"))?;
    let parent_parts: Vec<&str> = relative_path
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    let parent = ensure_directory_chain(root, &parent_parts[..parent_parts.len() - 1])?;
    Ok(parent.join(file_name))
}

fn ensure_directory_chain(root: &Path, parts: &[&str]) -> Result<PathBuf, AppError> {
    let mut current = root.to_path_buf();
    for part in parts {
        current.push(part);
        match std::fs::symlink_metadata(&current) {
            Ok(metadata) => {
                if is_link_like(&metadata) || !metadata.is_dir() {
                    return Err(AppError::new(
                        AppErrorCode::PathOutsideRoot,
                        "a Project Store backup path is not a plain directory",
                    ));
                }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                std::fs::create_dir(&current).map_err(|error| {
                    AppError::io("create a Project Store backup directory", &error)
                })?;
                let metadata = std::fs::symlink_metadata(&current)
                    .map_err(|error| AppError::io("inspect a backup directory", &error))?;
                if is_link_like(&metadata) || !metadata.is_dir() {
                    return Err(AppError::new(
                        AppErrorCode::PathOutsideRoot,
                        "a Project Store backup path is not a plain directory",
                    ));
                }
            }
            Err(error) => {
                return Err(AppError::io(
                    "inspect a Project Store backup directory",
                    &error,
                ))
            }
        }
    }
    let canonical = std::fs::canonicalize(&current)
        .map_err(|error| AppError::io("canonicalize a Project Store backup directory", &error))?;
    if !canonical.starts_with(root) {
        return Err(AppError::new(
            AppErrorCode::PathOutsideRoot,
            "Project Store backup path escapes its root",
        ));
    }
    Ok(canonical)
}

fn stage_copy(source: &Path, destination: &Path, expected_hash: &str) -> Result<PathBuf, AppError> {
    let parent = destination
        .parent()
        .ok_or_else(|| invalid_backup("a backup destination has no parent directory"))?;
    let staging = parent.join(format!(
        "{STAGING_PREFIX}{}{STAGING_SUFFIX}",
        Uuid::new_v4()
    ));
    let outcome = (|| -> Result<(), AppError> {
        let mut source_file = std::fs::File::open(source)
            .map_err(|error| AppError::io("read a Docs source file for backup", &error))?;
        let mut staging_file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&staging)
            .map_err(|error| AppError::io("create a backup staging file", &error))?;
        let mut buffer = [0_u8; 64 * 1024];
        loop {
            let read = source_file
                .read(&mut buffer)
                .map_err(|error| AppError::io("read a Docs source file for backup", &error))?;
            if read == 0 {
                break;
            }
            io::Write::write_all(&mut staging_file, &buffer[..read])
                .map_err(|error| AppError::io("write a backup staging file", &error))?;
        }
        staging_file
            .sync_all()
            .map_err(|error| AppError::io("flush a backup staging file", &error))?;
        drop(staging_file);
        if sha256_file(&staging)? != expected_hash {
            return Err(AppError::conflict(
                "the staged backup copy does not match the source hash",
            ));
        }
        match sha256_file(source) {
            Ok(hash) if hash == expected_hash => Ok(()),
            Ok(_) => Err(AppError::conflict(
                "the Docs source changed while the backup copy was staged",
            )),
            Err(_) => Err(AppError::conflict(
                "the Docs source became unavailable while the backup copy was staged",
            )),
        }
    })();
    if let Err(error) = outcome {
        let _ = std::fs::remove_file(&staging);
        return Err(error);
    }
    Ok(staging)
}

fn existing_destination(path: &Path) -> ExistingDestination {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) if is_link_like(&metadata) || !metadata.is_file() => {
            ExistingDestination::Preserve
        }
        Ok(_) => match sha256_file(path) {
            Ok(hash) => ExistingDestination::Verified { hash },
            Err(_) => ExistingDestination::Preserve,
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => ExistingDestination::Absent,
        Err(_) => ExistingDestination::Preserve,
    }
}

fn ensure_existing_directory(path: &Path) -> Result<(), AppError> {
    let metadata = std::fs::symlink_metadata(path)
        .map_err(|_| invalid_backup("the Project Store backup directory is unavailable"))?;
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(invalid_backup(
            "the Project Store backup directory is not a plain directory",
        ));
    }
    Ok(())
}

fn validate_relative_path(value: &str) -> Result<(), AppError> {
    let value = value.trim();
    if value.is_empty()
        || value.len() > MAX_RELATIVE_PATH_LENGTH
        || value.chars().any(char::is_control)
    {
        return Err(invalid_backup("a Docs file path is invalid"));
    }
    let path = Path::new(value);
    if path.is_absolute() {
        return Err(invalid_backup("a Docs file path escapes its root"));
    }
    let mut components = 0;
    for component in path.components() {
        let Component::Normal(part) = component else {
            return Err(invalid_backup("a Docs file path escapes its root"));
        };
        let part = part
            .to_str()
            .ok_or_else(|| invalid_backup("a Docs file path is not valid Unicode"))?;
        if part.eq_ignore_ascii_case(GIT_DIRECTORY_NAME) {
            return Err(invalid_backup("a Docs file path points into Git internals"));
        }
        components += 1;
    }
    if components == 0 {
        return Err(invalid_backup("a Docs file path is invalid"));
    }
    Ok(())
}

fn has_link_component(root: &Path, relative_path: &str) -> bool {
    let mut current = root.to_path_buf();
    for component in relative_path.split('/') {
        current.push(component);
        match std::fs::symlink_metadata(&current) {
            Ok(metadata) if is_link_like(&metadata) => return true,
            Ok(_) => {}
            Err(_) => return false,
        }
    }
    false
}

fn is_link_like(metadata: &std::fs::Metadata) -> bool {
    let file_type = metadata.file_type();
    if file_type.is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::FileTypeExt;
        if file_type.is_symlink_dir() || file_type.is_symlink_file() {
            return true;
        }
    }
    false
}

fn path_string(path: &Path) -> Result<String, AppError> {
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| invalid_backup("a backup path is not valid Unicode"))
}

fn invalid_backup(message: impl Into<String>) -> AppError {
    AppError::new(AppErrorCode::DocsBackup, message)
}
