use rusqlite::{params, OptionalExtension, Row};
use uuid::Uuid;

use crate::db::AppDatabase;
use crate::error::AppError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReconciliationStateRecord {
    pub(crate) docs_root_id: String,
    pub(crate) project_id: String,
    pub(crate) last_observed_head: Option<String>,
    pub(crate) last_observed_branch: Option<String>,
    pub(crate) current_head: Option<String>,
    pub(crate) current_branch: Option<String>,
    pub(crate) context_status: String,
    pub(crate) context_changed: bool,
    pub(crate) context_paused: bool,
    pub(crate) pending_added: i64,
    pub(crate) pending_modified: i64,
    pub(crate) pending_missing: i64,
    pub(crate) last_reconciled_at: String,
    pub(crate) updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PendingChangeRecord {
    pub(crate) id: String,
    pub(crate) docs_root_id: String,
    pub(crate) project_id: String,
    pub(crate) relative_path: String,
    pub(crate) change_kind: String,
    pub(crate) reference_hash: Option<String>,
    pub(crate) current_hash: Option<String>,
    pub(crate) detected_at: String,
    pub(crate) updated_at: String,
}

impl PendingChangeRecord {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        id: String,
        docs_root_id: &str,
        project_id: &str,
        relative_path: String,
        change_kind: &str,
        reference_hash: Option<String>,
        current_hash: Option<String>,
        timestamp: &str,
    ) -> Self {
        Self {
            id,
            docs_root_id: docs_root_id.to_owned(),
            project_id: project_id.to_owned(),
            relative_path,
            change_kind: change_kind.to_owned(),
            reference_hash,
            current_hash,
            detected_at: timestamp.to_owned(),
            updated_at: timestamp.to_owned(),
        }
    }

    pub(crate) fn new_id() -> String {
        Uuid::new_v4().to_string()
    }
}

pub(crate) struct DocsReconciliationRepository<'a> {
    database: &'a AppDatabase,
}

impl<'a> DocsReconciliationRepository<'a> {
    pub(crate) fn new(database: &'a AppDatabase) -> Self {
        Self { database }
    }

    pub(crate) fn get_state(
        &self,
        project_id: &str,
        docs_root_id: &str,
    ) -> Result<Option<ReconciliationStateRecord>, AppError> {
        let connection = self.database.lock()?;
        Ok(connection
            .query_row(
                &format!(
                    "SELECT {STATE_COLUMNS} FROM docs_reconciliation_state \
                     WHERE project_id = ?1 AND docs_root_id = ?2"
                ),
                params![project_id, docs_root_id],
                state_from_row,
            )
            .optional()?)
    }

    pub(crate) fn list_items(
        &self,
        project_id: &str,
        docs_root_id: &str,
    ) -> Result<Vec<PendingChangeRecord>, AppError> {
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {ITEM_COLUMNS} FROM docs_reconciliation_items \
             WHERE project_id = ?1 AND docs_root_id = ?2 \
             ORDER BY relative_path COLLATE NOCASE, relative_path"
        ))?;
        let rows = statement.query_map(params![project_id, docs_root_id], item_from_row)?;
        let mut items = Vec::new();
        for item in rows {
            items.push(item?);
        }
        Ok(items)
    }

    pub(crate) fn replace_snapshot(
        &self,
        state: &ReconciliationStateRecord,
        items: &[PendingChangeRecord],
    ) -> Result<(), AppError> {
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        transaction.execute(
            "DELETE FROM docs_reconciliation_items WHERE project_id = ?1 AND docs_root_id = ?2",
            params![state.project_id, state.docs_root_id],
        )?;
        for item in items {
            transaction.execute(
                "INSERT INTO docs_reconciliation_items (\
                    id, docs_root_id, project_id, relative_path, change_kind, reference_hash, \
                    current_hash, detected_at, updated_at\
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    item.id,
                    item.docs_root_id,
                    item.project_id,
                    item.relative_path,
                    item.change_kind,
                    item.reference_hash,
                    item.current_hash,
                    item.detected_at,
                    item.updated_at,
                ],
            )?;
        }
        transaction.execute(
            "INSERT INTO docs_reconciliation_state (\
                docs_root_id, project_id, last_observed_head, last_observed_branch, current_head, \
                current_branch, context_status, context_changed, context_paused, pending_added, \
                pending_modified, pending_missing, last_reconciled_at, updated_at\
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14) \
             ON CONFLICT(docs_root_id) DO UPDATE SET \
                project_id = excluded.project_id, \
                last_observed_head = excluded.last_observed_head, \
                last_observed_branch = excluded.last_observed_branch, \
                current_head = excluded.current_head, \
                current_branch = excluded.current_branch, \
                context_status = excluded.context_status, \
                context_changed = excluded.context_changed, \
                context_paused = excluded.context_paused, \
                pending_added = excluded.pending_added, \
                pending_modified = excluded.pending_modified, \
                pending_missing = excluded.pending_missing, \
                last_reconciled_at = excluded.last_reconciled_at, \
                updated_at = excluded.updated_at",
            params![
                state.docs_root_id,
                state.project_id,
                state.last_observed_head,
                state.last_observed_branch,
                state.current_head,
                state.current_branch,
                state.context_status,
                i64::from(state.context_changed),
                i64::from(state.context_paused),
                state.pending_added,
                state.pending_modified,
                state.pending_missing,
                state.last_reconciled_at,
                state.updated_at,
            ],
        )?;
        transaction.commit()?;
        Ok(())
    }
}

const STATE_COLUMNS: &str = "docs_root_id, project_id, last_observed_head, last_observed_branch, \
    current_head, current_branch, context_status, context_changed, context_paused, pending_added, \
    pending_modified, pending_missing, last_reconciled_at, updated_at";

const ITEM_COLUMNS: &str = "id, docs_root_id, project_id, relative_path, change_kind, \
    reference_hash, current_hash, detected_at, updated_at";

fn state_from_row(row: &Row<'_>) -> rusqlite::Result<ReconciliationStateRecord> {
    Ok(ReconciliationStateRecord {
        docs_root_id: row.get(0)?,
        project_id: row.get(1)?,
        last_observed_head: row.get(2)?,
        last_observed_branch: row.get(3)?,
        current_head: row.get(4)?,
        current_branch: row.get(5)?,
        context_status: row.get(6)?,
        context_changed: row.get::<_, i64>(7)? != 0,
        context_paused: row.get::<_, i64>(8)? != 0,
        pending_added: row.get(9)?,
        pending_modified: row.get(10)?,
        pending_missing: row.get(11)?,
        last_reconciled_at: row.get(12)?,
        updated_at: row.get(13)?,
    })
}

fn item_from_row(row: &Row<'_>) -> rusqlite::Result<PendingChangeRecord> {
    Ok(PendingChangeRecord {
        id: row.get(0)?,
        docs_root_id: row.get(1)?,
        project_id: row.get(2)?,
        relative_path: row.get(3)?,
        change_kind: row.get(4)?,
        reference_hash: row.get(5)?,
        current_hash: row.get(6)?,
        detected_at: row.get(7)?,
        updated_at: row.get(8)?,
    })
}
