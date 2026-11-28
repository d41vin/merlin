use rusqlite::{params, OptionalExtension, Row};
use uuid::Uuid;

use crate::db::AppDatabase;
use crate::error::AppError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DocsBackupStateRecord {
    pub(crate) docs_root_id: String,
    pub(crate) project_id: String,
    pub(crate) state: String,
    pub(crate) docs_root_relative_path: String,
    pub(crate) enrolled_at: Option<String>,
    pub(crate) last_refreshed_at: Option<String>,
    pub(crate) last_verified_at: Option<String>,
    pub(crate) updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DocsBackupFileRecord {
    pub(crate) id: String,
    pub(crate) project_id: String,
    pub(crate) docs_root_id: String,
    pub(crate) relative_path: String,
    pub(crate) source_hash: Option<String>,
    pub(crate) backup_hash: Option<String>,
    pub(crate) size_bytes: i64,
    pub(crate) status: String,
    pub(crate) backed_up_at: Option<String>,
    pub(crate) updated_at: String,
}

impl DocsBackupFileRecord {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        id: String,
        project_id: &str,
        docs_root_id: &str,
        relative_path: String,
        source_hash: Option<String>,
        backup_hash: Option<String>,
        size_bytes: u64,
        status: &str,
        backed_up_at: Option<String>,
        updated_at: &str,
    ) -> Self {
        Self {
            id,
            project_id: project_id.to_owned(),
            docs_root_id: docs_root_id.to_owned(),
            relative_path,
            source_hash,
            backup_hash,
            size_bytes: i64::try_from(size_bytes).unwrap_or(i64::MAX),
            status: status.to_owned(),
            backed_up_at,
            updated_at: updated_at.to_owned(),
        }
    }

    pub(crate) fn new_id() -> String {
        Uuid::new_v4().to_string()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DocsBaselineRecord {
    pub(crate) id: String,
    pub(crate) project_id: String,
    pub(crate) docs_root_id: String,
    pub(crate) relative_path: String,
    pub(crate) repository_hash: String,
    pub(crate) backup_hash: String,
    pub(crate) repository_head: Option<String>,
    pub(crate) repository_branch: Option<String>,
    pub(crate) state: String,
    pub(crate) recorded_at: String,
    pub(crate) updated_at: String,
}

impl DocsBaselineRecord {
    pub(crate) fn new_id() -> String {
        Uuid::new_v4().to_string()
    }
}

pub(crate) struct DocsBackupRepository<'a> {
    database: &'a AppDatabase,
}

impl<'a> DocsBackupRepository<'a> {
    pub(crate) fn new(database: &'a AppDatabase) -> Self {
        Self { database }
    }

    pub(crate) fn get_state(
        &self,
        project_id: &str,
        docs_root_id: &str,
    ) -> Result<Option<DocsBackupStateRecord>, AppError> {
        let connection = self.database.lock()?;
        Ok(connection
            .query_row(
                &format!(
                    "SELECT {STATE_COLUMNS} FROM docs_backup_state \
                     WHERE project_id = ?1 AND docs_root_id = ?2"
                ),
                params![project_id, docs_root_id],
                state_from_row,
            )
            .optional()?)
    }

    pub(crate) fn list_files(
        &self,
        project_id: &str,
        docs_root_id: &str,
    ) -> Result<Vec<DocsBackupFileRecord>, AppError> {
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {FILE_COLUMNS} FROM docs_backup_files \
             WHERE project_id = ?1 AND docs_root_id = ?2 \
             ORDER BY relative_path COLLATE NOCASE, relative_path"
        ))?;
        let rows = statement.query_map(params![project_id, docs_root_id], file_from_row)?;
        let mut files = Vec::new();
        for file in rows {
            files.push(file?);
        }
        Ok(files)
    }

    pub(crate) fn list_baselines(
        &self,
        project_id: &str,
        docs_root_id: &str,
    ) -> Result<Vec<DocsBaselineRecord>, AppError> {
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {BASELINE_COLUMNS} FROM docs_baselines \
             WHERE project_id = ?1 AND docs_root_id = ?2 \
             ORDER BY relative_path COLLATE NOCASE, relative_path"
        ))?;
        let rows = statement.query_map(params![project_id, docs_root_id], baseline_from_row)?;
        let mut baselines = Vec::new();
        for baseline in rows {
            baselines.push(baseline?);
        }
        Ok(baselines)
    }

    pub(crate) fn get_baseline(
        &self,
        project_id: &str,
        docs_root_id: &str,
        relative_path: &str,
    ) -> Result<Option<DocsBaselineRecord>, AppError> {
        let connection = self.database.lock()?;
        Ok(connection
            .query_row(
                &format!(
                    "SELECT {BASELINE_COLUMNS} FROM docs_baselines \
                     WHERE project_id = ?1 AND docs_root_id = ?2 AND relative_path = ?3"
                ),
                params![project_id, docs_root_id, relative_path],
                baseline_from_row,
            )
            .optional()?)
    }

    /// Replaces the complete metadata snapshot for one Docs root in a single transaction. Backup
    /// files themselves are never deleted or rewritten by this method.
    pub(crate) fn commit_snapshot(
        &self,
        state: &DocsBackupStateRecord,
        files: &[DocsBackupFileRecord],
        baselines: &[DocsBaselineRecord],
    ) -> Result<(), AppError> {
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        transaction.execute(
            "DELETE FROM docs_baselines WHERE project_id = ?1 AND docs_root_id = ?2",
            params![state.project_id, state.docs_root_id],
        )?;
        transaction.execute(
            "DELETE FROM docs_backup_files WHERE project_id = ?1 AND docs_root_id = ?2",
            params![state.project_id, state.docs_root_id],
        )?;
        transaction.execute(
            "DELETE FROM docs_edit_state WHERE project_id = ?1 AND docs_root_id = ?2",
            params![state.project_id, state.docs_root_id],
        )?;

        for file in files {
            transaction.execute(
                "INSERT INTO docs_backup_files (\
                    id, project_id, docs_root_id, relative_path, source_hash, backup_hash, \
                    size_bytes, status, backed_up_at, updated_at\
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    file.id,
                    file.project_id,
                    file.docs_root_id,
                    file.relative_path,
                    file.source_hash,
                    file.backup_hash,
                    file.size_bytes,
                    file.status,
                    file.backed_up_at,
                    file.updated_at,
                ],
            )?;
        }

        for baseline in baselines {
            transaction.execute(
                "INSERT INTO docs_baselines (\
                    id, project_id, docs_root_id, relative_path, repository_hash, backup_hash, \
                    repository_head, repository_branch, state, recorded_at, updated_at\
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    baseline.id,
                    baseline.project_id,
                    baseline.docs_root_id,
                    baseline.relative_path,
                    baseline.repository_hash,
                    baseline.backup_hash,
                    baseline.repository_head,
                    baseline.repository_branch,
                    baseline.state,
                    baseline.recorded_at,
                    baseline.updated_at,
                ],
            )?;
        }

        transaction.execute(
            "INSERT INTO docs_backup_state (\
                docs_root_id, project_id, state, docs_root_relative_path, enrolled_at, \
                last_refreshed_at, last_verified_at, updated_at\
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) \
             ON CONFLICT(docs_root_id) DO UPDATE SET \
                project_id = excluded.project_id, \
                state = excluded.state, \
                docs_root_relative_path = excluded.docs_root_relative_path, \
                enrolled_at = excluded.enrolled_at, \
                last_refreshed_at = excluded.last_refreshed_at, \
                last_verified_at = excluded.last_verified_at, \
                updated_at = excluded.updated_at",
            params![
                state.docs_root_id,
                state.project_id,
                state.state,
                state.docs_root_relative_path,
                state.enrolled_at,
                state.last_refreshed_at,
                state.last_verified_at,
                state.updated_at,
            ],
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub(crate) fn set_deferred(
        &self,
        project_id: &str,
        docs_root_id: &str,
        docs_root_relative_path: &str,
        timestamp: &str,
    ) -> Result<(), AppError> {
        let connection = self.database.lock()?;
        connection.execute(
            "INSERT INTO docs_backup_state (\
                docs_root_id, project_id, state, docs_root_relative_path, enrolled_at, \
                last_refreshed_at, last_verified_at, updated_at\
             ) VALUES (?1, ?2, 'deferred', ?3, NULL, NULL, NULL, ?4) \
             ON CONFLICT(docs_root_id) DO UPDATE SET \
                project_id = excluded.project_id, \
                state = 'deferred', \
                docs_root_relative_path = excluded.docs_root_relative_path, \
                updated_at = excluded.updated_at",
            params![docs_root_id, project_id, docs_root_relative_path, timestamp],
        )?;
        Ok(())
    }
}

const STATE_COLUMNS: &str = "docs_root_id, project_id, state, docs_root_relative_path, \
    enrolled_at, last_refreshed_at, last_verified_at, updated_at";

const FILE_COLUMNS: &str = "id, project_id, docs_root_id, relative_path, source_hash, \
    backup_hash, size_bytes, status, backed_up_at, updated_at";

const BASELINE_COLUMNS: &str = "id, project_id, docs_root_id, relative_path, repository_hash, \
    backup_hash, repository_head, repository_branch, state, recorded_at, updated_at";

fn state_from_row(row: &Row<'_>) -> rusqlite::Result<DocsBackupStateRecord> {
    Ok(DocsBackupStateRecord {
        docs_root_id: row.get(0)?,
        project_id: row.get(1)?,
        state: row.get(2)?,
        docs_root_relative_path: row.get(3)?,
        enrolled_at: row.get(4)?,
        last_refreshed_at: row.get(5)?,
        last_verified_at: row.get(6)?,
        updated_at: row.get(7)?,
    })
}

fn file_from_row(row: &Row<'_>) -> rusqlite::Result<DocsBackupFileRecord> {
    Ok(DocsBackupFileRecord {
        id: row.get(0)?,
        project_id: row.get(1)?,
        docs_root_id: row.get(2)?,
        relative_path: row.get(3)?,
        source_hash: row.get(4)?,
        backup_hash: row.get(5)?,
        size_bytes: row.get(6)?,
        status: row.get(7)?,
        backed_up_at: row.get(8)?,
        updated_at: row.get(9)?,
    })
}

fn baseline_from_row(row: &Row<'_>) -> rusqlite::Result<DocsBaselineRecord> {
    Ok(DocsBaselineRecord {
        id: row.get(0)?,
        project_id: row.get(1)?,
        docs_root_id: row.get(2)?,
        relative_path: row.get(3)?,
        repository_hash: row.get(4)?,
        backup_hash: row.get(5)?,
        repository_head: row.get(6)?,
        repository_branch: row.get(7)?,
        state: row.get(8)?,
        recorded_at: row.get(9)?,
        updated_at: row.get(10)?,
    })
}
