use std::path::Path;

use uuid::Uuid;

use crate::db::edits::{DocsEditRepository, FileVersionRecord};
use crate::db::AppDatabase;
use crate::error::{AppError, AppErrorCode};
use crate::filesystem::atomic;
use crate::filesystem::confined;
use crate::filesystem::hash::sha256_file;

pub(crate) const MAX_VERSIONS: usize = 30;
const VERSIONS_DIRECTORY: &str = "versions";

pub(crate) struct DocsVersionService<'a> {
    edits: DocsEditRepository<'a>,
}

impl<'a> DocsVersionService<'a> {
    pub(crate) fn new(database: &'a AppDatabase) -> Self {
        Self {
            edits: DocsEditRepository::new(database),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn checkpoint(
        &self,
        project_id: &str,
        docs_root_id: &str,
        project_store: &Path,
        relative_path: &str,
        side: &str,
        content_hash: &str,
        bytes: &[u8],
        reason: &str,
        timestamp: &str,
    ) -> Result<bool, AppError> {
        if !matches!(side, "repository" | "backup" | "project_store") {
            return Err(AppError::database());
        }
        let version_directory =
            confined::ensure_directory_chain(project_store, &[VERSIONS_DIRECTORY, docs_root_id])?;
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
        let existing = self
            .edits
            .list_versions(project_id, docs_root_id, relative_path, side)?;
        let deduplicated = existing
            .iter()
            .any(|version| version.content_hash == content_hash);
        let storage_reference = format!("{VERSIONS_DIRECTORY}/{docs_root_id}/{content_hash}");
        self.edits.upsert_version(&FileVersionRecord {
            id: Uuid::new_v4().to_string(),
            project_id: project_id.to_owned(),
            docs_root_id: docs_root_id.to_owned(),
            relative_path: relative_path.to_owned(),
            side: side.to_owned(),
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

    pub(crate) fn prune(
        &self,
        project_id: &str,
        docs_root_id: &str,
        project_store: &Path,
        relative_path: &str,
        side: &str,
    ) -> Result<(), AppError> {
        let removed = self.edits.prune_versions(
            project_id,
            docs_root_id,
            relative_path,
            side,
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
}
