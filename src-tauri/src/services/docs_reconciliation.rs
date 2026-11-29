use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::db::backups::{DocsBackupRepository, DocsBaselineRecord};
use crate::db::docs::{DocsFileRecord, DocsFilesRepository};
use crate::db::projects::ProjectsRepository;
use crate::db::reconciliation::{
    DocsReconciliationRepository, PendingChangeRecord, ReconciliationStateRecord,
};
use crate::db::trash::DocsTrashRepository;
use crate::db::{utc_timestamp, AppDatabase};
use crate::error::{AppError, AppErrorCode};
use crate::filesystem::confined;
use crate::filesystem::hash::sha256_bytes;
use crate::filesystem::path::RegisteredRoot;
use crate::services::docs::{DocsFileStatus, DocsManifest, MAX_DOCUMENT_BYTES};
use crate::services::docs_versions::DocsVersionService;
use crate::services::git_context::{GitContext, GitContextService, GitContextStatus};
use crate::services::projects::{DocsRootKind, DocsRootStatus, ProjectService, ProjectSummary};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DocsContextStatus {
    Available,
    Detached,
    Unavailable,
    NotApplicable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DocsPendingChangeKind {
    Added,
    Modified,
    Missing,
}

impl DocsPendingChangeKind {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "added" => Some(Self::Added),
            "modified" => Some(Self::Modified),
            "missing" => Some(Self::Missing),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Added => "added",
            Self::Modified => "modified",
            Self::Missing => "missing",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocsPendingChange {
    pub relative_path: String,
    pub kind: DocsPendingChangeKind,
    pub reference_hash: Option<String>,
    pub current_hash: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocsReconciliationStatus {
    pub project_id: String,
    pub docs_root_id: String,
    pub docs_root_available: bool,
    pub current_head: Option<String>,
    pub current_branch: Option<String>,
    pub last_observed_head: Option<String>,
    pub last_observed_branch: Option<String>,
    pub context_status: DocsContextStatus,
    pub context_changed: bool,
    pub context_paused: bool,
    pub pending_added: usize,
    pub pending_modified: usize,
    pub pending_missing: usize,
    pub items: Vec<DocsPendingChange>,
    pub last_reconciled_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocsReconciliationResult {
    pub status: DocsReconciliationStatus,
    pub manifest: Option<DocsManifest>,
}

pub struct DocsReconciliationService<'a> {
    projects: ProjectService<'a>,
    project_records: ProjectsRepository<'a>,
    backups: DocsBackupRepository<'a>,
    files: DocsFilesRepository<'a>,
    reconciliation: DocsReconciliationRepository<'a>,
    trash: DocsTrashRepository<'a>,
    versions: DocsVersionService<'a>,
    docs: crate::services::docs::DocsService<'a>,
}

impl<'a> DocsReconciliationService<'a> {
    pub fn new(database: &'a AppDatabase) -> Self {
        Self {
            projects: ProjectService::new(database),
            project_records: ProjectsRepository::new(database),
            backups: DocsBackupRepository::new(database),
            files: DocsFilesRepository::new(database),
            reconciliation: DocsReconciliationRepository::new(database),
            trash: DocsTrashRepository::new(database),
            versions: DocsVersionService::new(database),
            docs: crate::services::docs::DocsService::new(database),
        }
    }

    pub fn watch_target(&self, project_id: &str) -> Result<PathBuf, AppError> {
        let root = self.resolve_root(project_id)?;
        if !root.available {
            return Err(AppError::new(
                AppErrorCode::InvalidDocsRoot,
                "Docs root is not available for watching",
            ));
        }
        Ok(root.docs_root_path)
    }

    /// Accepts the current repository HEAD/branch after an explicit user confirmation. The prior
    /// backup, baseline, and pending items remain; no file is written.
    pub fn acknowledge_context(
        &self,
        project_id: &str,
    ) -> Result<DocsReconciliationResult, AppError> {
        let first = self.reconcile(project_id)?;
        if !first.status.docs_root_available {
            return Err(crate::error::AppError::new(
                AppErrorCode::InvalidDocsRoot,
                "the Docs root is unavailable; the repository context cannot be confirmed",
            ));
        }
        let Some(head) = first.status.current_head.clone() else {
            return Err(crate::error::AppError::new(
                AppErrorCode::InvalidRepository,
                "the current repository HEAD is unavailable",
            ));
        };
        let branch = first.status.current_branch.clone();
        let root = self.resolve_root(project_id)?;
        let timestamp = utc_timestamp()?;
        self.project_records.record_observed_context(
            project_id,
            Some(&head),
            branch.as_deref(),
            &timestamp,
        )?;
        let previous_items = self
            .reconciliation
            .list_items(project_id, &root.docs_root_id)?;
        self.reconciliation.replace_snapshot(
            &ReconciliationStateRecord {
                docs_root_id: root.docs_root_id.clone(),
                project_id: project_id.to_owned(),
                last_observed_head: Some(head.clone()),
                last_observed_branch: branch.clone(),
                current_head: Some(head),
                current_branch: branch,
                context_status: "available".to_owned(),
                context_changed: false,
                context_paused: false,
                pending_added: i64::try_from(first.status.pending_added).unwrap_or(i64::MAX),
                pending_modified: i64::try_from(first.status.pending_modified).unwrap_or(i64::MAX),
                pending_missing: i64::try_from(first.status.pending_missing).unwrap_or(i64::MAX),
                last_reconciled_at: timestamp.clone(),
                updated_at: timestamp,
            },
            &previous_items,
        )?;
        self.reconcile(project_id)
    }

    pub fn reconcile(&self, project_id: &str) -> Result<DocsReconciliationResult, AppError> {
        let root = self.resolve_root(project_id)?;
        let timestamp = utc_timestamp()?;
        let previous_state = self
            .reconciliation
            .get_state(project_id, &root.docs_root_id)?;
        let previous_items = self
            .reconciliation
            .list_items(project_id, &root.docs_root_id)?;

        if !root.available {
            return self.reconcile_unavailable(&root, previous_state, previous_items, &timestamp);
        }

        let previous_manifest = self.files.list(project_id, &root.docs_root_id)?;
        let baselines = self
            .backups
            .list_baselines(project_id, &root.docs_root_id)?;
        let manifest = self.docs.scan_manifest(project_id)?;

        let items = match root.kind {
            DocsRootKind::ProjectStore => Vec::new(),
            DocsRootKind::Repository => {
                let tombstoned = self
                    .trash
                    .list_active_paths(project_id, &root.docs_root_id)?
                    .into_iter()
                    .collect();
                compute_pending_changes(
                    project_id,
                    &root.docs_root_id,
                    &manifest,
                    &previous_manifest,
                    &baselines,
                    &previous_items,
                    &tombstoned,
                    &timestamp,
                )?
            }
        };
        self.snapshot_missing_backups(project_id, &root, &items, &baselines, &timestamp)?;

        let context = resolve_context(root.kind, root.repository_path.as_deref(), &previous_state);
        let pending_added = items
            .iter()
            .filter(|item| item.change_kind == DocsPendingChangeKind::Added.as_str())
            .count();
        let pending_modified = items
            .iter()
            .filter(|item| item.change_kind == DocsPendingChangeKind::Modified.as_str())
            .count();
        let pending_missing = items
            .iter()
            .filter(|item| item.change_kind == DocsPendingChangeKind::Missing.as_str())
            .count();
        let state = ReconciliationStateRecord {
            docs_root_id: root.docs_root_id.clone(),
            project_id: project_id.to_owned(),
            last_observed_head: context.last_observed_head.clone(),
            last_observed_branch: context.last_observed_branch.clone(),
            current_head: context.current_head.clone(),
            current_branch: context.current_branch.clone(),
            context_status: context.status.as_str().to_owned(),
            context_changed: context.changed,
            context_paused: context.paused,
            pending_added: i64::try_from(pending_added).unwrap_or(i64::MAX),
            pending_modified: i64::try_from(pending_modified).unwrap_or(i64::MAX),
            pending_missing: i64::try_from(pending_missing).unwrap_or(i64::MAX),
            last_reconciled_at: timestamp.clone(),
            updated_at: timestamp.clone(),
        };
        let records = pending_records(
            project_id,
            &root.docs_root_id,
            &items,
            &previous_items,
            &timestamp,
        );
        self.reconciliation.replace_snapshot(&state, &records)?;
        if root.kind == DocsRootKind::Repository
            && self.project_records.get_connection(project_id)?.is_some()
        {
            if context.status != DocsContextStatus::Unavailable {
                self.project_records.record_observed_context(
                    project_id,
                    context.current_head.as_deref(),
                    context.current_branch.as_deref(),
                    &timestamp,
                )?;
            } else {
                self.project_records
                    .mark_reconciled(project_id, &timestamp)?;
            }
        }
        let status = self.status_from_state(project_id, &root, Some(&state), &records, true)?;
        Ok(DocsReconciliationResult {
            status,
            manifest: Some(manifest),
        })
    }

    fn reconcile_unavailable(
        &self,
        root: &ResolvedRoot,
        previous_state: Option<ReconciliationStateRecord>,
        previous_items: Vec<PendingChangeRecord>,
        timestamp: &str,
    ) -> Result<DocsReconciliationResult, AppError> {
        let context = if root.kind == DocsRootKind::Repository {
            ContextResolution {
                last_observed_head: previous_state
                    .as_ref()
                    .and_then(|state| state.last_observed_head.clone()),
                last_observed_branch: previous_state
                    .as_ref()
                    .and_then(|state| state.last_observed_branch.clone()),
                current_head: previous_state
                    .as_ref()
                    .and_then(|state| state.current_head.clone()),
                current_branch: previous_state
                    .as_ref()
                    .and_then(|state| state.current_branch.clone()),
                status: DocsContextStatus::Unavailable,
                changed: previous_state
                    .as_ref()
                    .is_some_and(|state| state.context_changed),
                paused: true,
            }
        } else {
            ContextResolution {
                last_observed_head: None,
                last_observed_branch: None,
                current_head: None,
                current_branch: None,
                status: DocsContextStatus::NotApplicable,
                changed: false,
                paused: true,
            }
        };
        let pending_added = previous_items
            .iter()
            .filter(|item| item.change_kind == DocsPendingChangeKind::Added.as_str())
            .count();
        let pending_modified = previous_items
            .iter()
            .filter(|item| item.change_kind == DocsPendingChangeKind::Modified.as_str())
            .count();
        let pending_missing = previous_items
            .iter()
            .filter(|item| item.change_kind == DocsPendingChangeKind::Missing.as_str())
            .count();
        let state = ReconciliationStateRecord {
            docs_root_id: root.docs_root_id.clone(),
            project_id: root.project.id.clone(),
            last_observed_head: context.last_observed_head,
            last_observed_branch: context.last_observed_branch,
            current_head: context.current_head,
            current_branch: context.current_branch,
            context_status: context.status.as_str().to_owned(),
            context_changed: context.changed,
            context_paused: context.paused,
            pending_added: i64::try_from(pending_added).unwrap_or(i64::MAX),
            pending_modified: i64::try_from(pending_modified).unwrap_or(i64::MAX),
            pending_missing: i64::try_from(pending_missing).unwrap_or(i64::MAX),
            last_reconciled_at: timestamp.to_owned(),
            updated_at: timestamp.to_owned(),
        };
        self.reconciliation
            .replace_snapshot(&state, &previous_items)?;
        if root.kind == DocsRootKind::Repository
            && self
                .project_records
                .get_connection(&root.project.id)?
                .is_some()
        {
            self.project_records
                .mark_reconciled(&root.project.id, timestamp)?;
        }
        let status =
            self.status_from_state(&root.project.id, root, Some(&state), &previous_items, false)?;
        Ok(DocsReconciliationResult {
            status,
            manifest: None,
        })
    }

    fn status_from_state(
        &self,
        project_id: &str,
        root: &ResolvedRoot,
        state: Option<&ReconciliationStateRecord>,
        records: &[PendingChangeRecord],
        docs_root_available: bool,
    ) -> Result<DocsReconciliationStatus, AppError> {
        let items = records
            .iter()
            .map(pending_change)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(DocsReconciliationStatus {
            project_id: project_id.to_owned(),
            docs_root_id: root.docs_root_id.clone(),
            docs_root_available,
            current_head: state.and_then(|state| state.current_head.clone()),
            current_branch: state.and_then(|state| state.current_branch.clone()),
            last_observed_head: state.and_then(|state| state.last_observed_head.clone()),
            last_observed_branch: state.and_then(|state| state.last_observed_branch.clone()),
            context_status: state
                .map(|state| parse_context_status(&state.context_status))
                .transpose()?
                .unwrap_or(if root.kind == DocsRootKind::Repository {
                    DocsContextStatus::Unavailable
                } else {
                    DocsContextStatus::NotApplicable
                }),
            context_changed: state.is_some_and(|state| state.context_changed),
            context_paused: state.is_some_and(|state| state.context_paused),
            pending_added: items
                .iter()
                .filter(|item| item.kind == DocsPendingChangeKind::Added)
                .count(),
            pending_modified: items
                .iter()
                .filter(|item| item.kind == DocsPendingChangeKind::Modified)
                .count(),
            pending_missing: items
                .iter()
                .filter(|item| item.kind == DocsPendingChangeKind::Missing)
                .count(),
            items,
            last_reconciled_at: state.map(|state| state.last_reconciled_at.clone()),
        })
    }

    /// Copies a missing repository file's verified backup content into bounded recovery versions.
    /// The backup remains the primary copy; this proves a recoverable snapshot exists even if the
    /// backup is later replaced. Repeated reconciles deduplicate by content hash.
    fn snapshot_missing_backups(
        &self,
        project_id: &str,
        root: &ResolvedRoot,
        items: &[PendingChangeRecord],
        baselines: &[DocsBaselineRecord],
        timestamp: &str,
    ) -> Result<(), AppError> {
        if root.kind != DocsRootKind::Repository {
            return Ok(());
        }
        let backup_root = Path::new(&root.project.project_store_path).join("docs");
        if !backup_root.is_dir() {
            return Ok(());
        }
        let Ok(registered) = RegisteredRoot::register(&backup_root) else {
            return Ok(());
        };
        for item in items
            .iter()
            .filter(|item| item.change_kind == DocsPendingChangeKind::Missing.as_str())
        {
            let Some(baseline) = baselines
                .iter()
                .find(|baseline| baseline.relative_path == item.relative_path)
            else {
                continue;
            };
            let Ok(path) = confined::confined_regular_file(&registered, &item.relative_path) else {
                continue;
            };
            let Ok(metadata) = std::fs::metadata(&path) else {
                continue;
            };
            if !metadata.is_file() || metadata.len() > MAX_DOCUMENT_BYTES {
                continue;
            }
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            if bytes.len() as u64 > MAX_DOCUMENT_BYTES
                || sha256_bytes(&bytes) != baseline.backup_hash
            {
                continue;
            }
            self.versions.checkpoint(
                project_id,
                &root.docs_root_id,
                Path::new(&root.project.project_store_path),
                &item.relative_path,
                "backup",
                &baseline.backup_hash,
                &bytes,
                "checkpoint",
                timestamp,
            )?;
        }
        Ok(())
    }

    fn resolve_root(&self, project_id: &str) -> Result<ResolvedRoot, AppError> {
        let project = self.projects.get_project(project_id)?;
        let docs_root = self
            .project_records
            .get_docs_root(project_id)?
            .ok_or_else(|| invalid_root("Docs root is not configured"))?;
        let stored_status =
            DocsRootStatus::parse(&docs_root.status).ok_or_else(AppError::database)?;
        if stored_status != DocsRootStatus::Active {
            return Err(invalid_root("Docs root is not configured"));
        }
        let kind = DocsRootKind::parse(&docs_root.root_kind).ok_or_else(AppError::database)?;
        let docs_root_summary = project
            .docs_root
            .as_ref()
            .ok_or_else(|| invalid_root("Docs root is not configured"))?;
        let docs_root_path = PathBuf::from(&docs_root_summary.path);
        let available = docs_root_summary.available;
        let repository_path = if kind == DocsRootKind::Repository {
            project
                .repository
                .as_ref()
                .map(|repository| PathBuf::from(&repository.path))
        } else {
            None
        };
        Ok(ResolvedRoot {
            project,
            docs_root_id: docs_root.id,
            kind,
            docs_root_path,
            available,
            repository_path,
        })
    }
}

struct ResolvedRoot {
    project: ProjectSummary,
    docs_root_id: String,
    kind: DocsRootKind,
    docs_root_path: PathBuf,
    available: bool,
    repository_path: Option<PathBuf>,
}

struct ContextResolution {
    last_observed_head: Option<String>,
    last_observed_branch: Option<String>,
    current_head: Option<String>,
    current_branch: Option<String>,
    status: DocsContextStatus,
    changed: bool,
    paused: bool,
}

impl DocsContextStatus {
    fn as_str(self) -> &'static str {
        match self {
            Self::Available => "available",
            Self::Detached => "detached",
            Self::Unavailable => "unavailable",
            Self::NotApplicable => "not_applicable",
        }
    }
}

fn resolve_context(
    kind: DocsRootKind,
    repository_path: Option<&std::path::Path>,
    previous: &Option<ReconciliationStateRecord>,
) -> ContextResolution {
    if kind != DocsRootKind::Repository {
        return ContextResolution {
            last_observed_head: None,
            last_observed_branch: None,
            current_head: None,
            current_branch: None,
            status: DocsContextStatus::NotApplicable,
            changed: false,
            paused: false,
        };
    }
    let context = repository_path
        .map(GitContextService::read)
        .unwrap_or_else(GitContext::unavailable);
    let status = match context.status {
        GitContextStatus::Available => DocsContextStatus::Available,
        GitContextStatus::Detached => DocsContextStatus::Detached,
        GitContextStatus::Unavailable => DocsContextStatus::Unavailable,
    };
    if status == DocsContextStatus::Unavailable {
        return ContextResolution {
            last_observed_head: previous
                .as_ref()
                .and_then(|state| state.last_observed_head.clone()),
            last_observed_branch: previous
                .as_ref()
                .and_then(|state| state.last_observed_branch.clone()),
            current_head: context.head,
            current_branch: context.branch,
            status,
            changed: previous.as_ref().is_some_and(|state| state.context_changed),
            paused: true,
        };
    }
    let Some(previous) = previous.as_ref() else {
        return ContextResolution {
            last_observed_head: context.head.clone(),
            last_observed_branch: context.branch.clone(),
            current_head: context.head,
            current_branch: context.branch,
            status,
            changed: false,
            paused: false,
        };
    };
    let previous_known =
        previous.last_observed_head.is_some() || previous.last_observed_branch.is_some();
    if !previous_known {
        return ContextResolution {
            last_observed_head: context.head.clone(),
            last_observed_branch: context.branch.clone(),
            current_head: context.head,
            current_branch: context.branch,
            status,
            changed: false,
            paused: false,
        };
    }
    let same = previous.last_observed_head == context.head
        && previous.last_observed_branch == context.branch;
    ContextResolution {
        last_observed_head: previous.last_observed_head.clone(),
        last_observed_branch: previous.last_observed_branch.clone(),
        current_head: context.head,
        current_branch: context.branch,
        status,
        changed: !same,
        paused: !same,
    }
}

#[allow(clippy::too_many_arguments)]
fn compute_pending_changes(
    project_id: &str,
    docs_root_id: &str,
    manifest: &DocsManifest,
    previous_manifest: &[DocsFileRecord],
    baselines: &[DocsBaselineRecord],
    existing: &[PendingChangeRecord],
    tombstoned: &BTreeSet<String>,
    timestamp: &str,
) -> Result<Vec<PendingChangeRecord>, AppError> {
    let baseline_by_path: BTreeMap<&str, &str> = baselines
        .iter()
        .filter(|baseline| !tombstoned.contains(&baseline.relative_path))
        .map(|baseline| {
            (
                baseline.relative_path.as_str(),
                baseline.repository_hash.as_str(),
            )
        })
        .collect();
    let previous_by_path: BTreeMap<&str, Option<&str>> = previous_manifest
        .iter()
        .filter(|file| !tombstoned.contains(&file.relative_path))
        .map(|file| (file.relative_path.as_str(), file.content_hash.as_deref()))
        .collect();
    let existing_by_path: BTreeMap<&str, &PendingChangeRecord> = existing
        .iter()
        .filter(|item| !tombstoned.contains(&item.relative_path))
        .map(|item| (item.relative_path.as_str(), item))
        .collect();
    let mut items: BTreeMap<String, PendingChangeRecord> = BTreeMap::new();
    let mut current_paths: BTreeSet<String> = BTreeSet::new();

    for file in &manifest.files {
        if file.status == DocsFileStatus::Missing || file.status == DocsFileStatus::UnsupportedLink
        {
            continue;
        }
        if tombstoned.contains(&file.relative_path) {
            continue;
        }
        current_paths.insert(file.relative_path.clone());
        let current_hash = file.content_hash.clone();
        if let Some(reference) = baseline_by_path.get(file.relative_path.as_str()) {
            if current_hash.as_deref() != Some(*reference) {
                items.insert(
                    file.relative_path.clone(),
                    PendingChangeRecord::new(
                        PendingChangeRecord::new_id(),
                        docs_root_id,
                        project_id,
                        file.relative_path.clone(),
                        DocsPendingChangeKind::Modified.as_str(),
                        Some((*reference).to_owned()),
                        current_hash,
                        timestamp,
                    ),
                );
            }
            continue;
        }
        if let Some(existing) = existing_by_path.get(file.relative_path.as_str()) {
            if existing.current_hash == current_hash {
                items.insert(
                    file.relative_path.clone(),
                    PendingChangeRecord {
                        id: existing.id.clone(),
                        docs_root_id: docs_root_id.to_owned(),
                        project_id: project_id.to_owned(),
                        relative_path: file.relative_path.clone(),
                        change_kind: existing.change_kind.clone(),
                        reference_hash: existing.reference_hash.clone(),
                        current_hash: current_hash.clone(),
                        detected_at: existing.detected_at.clone(),
                        updated_at: timestamp.to_owned(),
                    },
                );
                continue;
            }
        }
        if let Some(reference) = previous_by_path
            .get(file.relative_path.as_str())
            .and_then(|value| *value)
        {
            if current_hash.as_deref() != Some(reference) {
                items.insert(
                    file.relative_path.clone(),
                    PendingChangeRecord::new(
                        PendingChangeRecord::new_id(),
                        docs_root_id,
                        project_id,
                        file.relative_path.clone(),
                        DocsPendingChangeKind::Modified.as_str(),
                        Some(reference.to_owned()),
                        current_hash,
                        timestamp,
                    ),
                );
            }
            continue;
        }
        items.insert(
            file.relative_path.clone(),
            PendingChangeRecord::new(
                PendingChangeRecord::new_id(),
                docs_root_id,
                project_id,
                file.relative_path.clone(),
                DocsPendingChangeKind::Added.as_str(),
                None,
                current_hash,
                timestamp,
            ),
        );
    }

    for (relative_path, reference_hash) in &baseline_by_path {
        if current_paths.contains(*relative_path) {
            continue;
        }
        items.insert(
            (*relative_path).to_owned(),
            PendingChangeRecord::new(
                PendingChangeRecord::new_id(),
                docs_root_id,
                project_id,
                (*relative_path).to_owned(),
                DocsPendingChangeKind::Missing.as_str(),
                Some((*reference_hash).to_owned()),
                None,
                timestamp,
            ),
        );
    }
    for (relative_path, reference_hash) in &previous_by_path {
        if current_paths.contains(*relative_path) || baseline_by_path.contains_key(*relative_path) {
            continue;
        }
        let reference_hash = existing_by_path
            .get(*relative_path)
            .and_then(|item| item.current_hash.clone())
            .or_else(|| reference_hash.map(str::to_owned));
        items.insert(
            (*relative_path).to_owned(),
            PendingChangeRecord::new(
                PendingChangeRecord::new_id(),
                docs_root_id,
                project_id,
                (*relative_path).to_owned(),
                DocsPendingChangeKind::Missing.as_str(),
                reference_hash,
                None,
                timestamp,
            ),
        );
    }
    for (relative_path, item) in &existing_by_path {
        if current_paths.contains(*relative_path)
            || baseline_by_path.contains_key(*relative_path)
            || previous_by_path.contains_key(*relative_path)
        {
            continue;
        }
        items.insert(
            (*relative_path).to_owned(),
            PendingChangeRecord::new(
                PendingChangeRecord::new_id(),
                docs_root_id,
                project_id,
                (*relative_path).to_owned(),
                DocsPendingChangeKind::Missing.as_str(),
                item.current_hash.clone(),
                None,
                timestamp,
            ),
        );
    }
    Ok(items.into_values().collect())
}

fn pending_records(
    project_id: &str,
    docs_root_id: &str,
    items: &[PendingChangeRecord],
    previous: &[PendingChangeRecord],
    timestamp: &str,
) -> Vec<PendingChangeRecord> {
    let previous_by_path: BTreeMap<&str, &PendingChangeRecord> = previous
        .iter()
        .map(|item| (item.relative_path.as_str(), item))
        .collect();
    items
        .iter()
        .map(|item| {
            let detected_at = previous_by_path
                .get(item.relative_path.as_str())
                .map(|previous| previous.detected_at.clone())
                .unwrap_or_else(|| timestamp.to_owned());
            PendingChangeRecord {
                id: item.id.clone(),
                docs_root_id: docs_root_id.to_owned(),
                project_id: project_id.to_owned(),
                relative_path: item.relative_path.clone(),
                change_kind: item.change_kind.clone(),
                reference_hash: item.reference_hash.clone(),
                current_hash: item.current_hash.clone(),
                detected_at,
                updated_at: timestamp.to_owned(),
            }
        })
        .collect()
}

fn pending_change(item: &PendingChangeRecord) -> Result<DocsPendingChange, AppError> {
    Ok(DocsPendingChange {
        relative_path: item.relative_path.clone(),
        kind: DocsPendingChangeKind::parse(&item.change_kind).ok_or_else(AppError::database)?,
        reference_hash: item.reference_hash.clone(),
        current_hash: item.current_hash.clone(),
    })
}

fn parse_context_status(value: &str) -> Result<DocsContextStatus, AppError> {
    match value {
        "available" => Ok(DocsContextStatus::Available),
        "detached" => Ok(DocsContextStatus::Detached),
        "unavailable" => Ok(DocsContextStatus::Unavailable),
        "not_applicable" => Ok(DocsContextStatus::NotApplicable),
        _ => Err(AppError::database()),
    }
}

fn invalid_root(message: impl Into<String>) -> AppError {
    AppError::new(AppErrorCode::InvalidDocsRoot, message)
}
