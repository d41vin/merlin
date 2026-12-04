use rusqlite::{params, Row};
use serde_json::Value;

use crate::db::AppDatabase;
use crate::error::AppError;

const ACTIVITY_COLUMNS: &str = "id, project_id, source, event_type, summary, occurred_at, \
                                 external_id, metadata_json, created_at";

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ActivityEventRecord {
    pub(crate) id: String,
    pub(crate) project_id: String,
    pub(crate) source: String,
    pub(crate) event_type: String,
    pub(crate) summary: String,
    pub(crate) occurred_at: String,
    pub(crate) external_id: Option<String>,
    pub(crate) metadata_json: String,
    pub(crate) created_at: String,
}

pub(crate) struct ActivityRepository<'a> {
    database: &'a AppDatabase,
}

impl<'a> ActivityRepository<'a> {
    pub(crate) fn new(database: &'a AppDatabase) -> Self {
        Self { database }
    }

    pub(crate) fn list(&self, project_id: &str) -> Result<Vec<ActivityEventRecord>, AppError> {
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {ACTIVITY_COLUMNS} FROM project_activity_events \
             WHERE project_id = ?1 \
             ORDER BY occurred_at DESC, created_at DESC, id DESC"
        ))?;
        let rows = statement.query_map(params![project_id], activity_from_row)?;
        let mut events = Vec::new();
        for event in rows {
            events.push(event?);
        }
        Ok(events)
    }

    pub(crate) fn insert_merlin(&self, event: &ActivityEventRecord) -> Result<(), AppError> {
        let connection = self.database.lock()?;
        insert_event(&connection, event)?;
        Ok(())
    }

    /// Deduplicates Git imports by the partial unique index on the commit identity. Returns the
    /// number of newly inserted commit events.
    pub(crate) fn insert_git_batch(
        &self,
        events: &[ActivityEventRecord],
    ) -> Result<usize, AppError> {
        if events.is_empty() {
            return Ok(0);
        }
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        let mut imported = 0;
        for event in events {
            imported += insert_event(&transaction, event)?;
        }
        transaction.commit()?;
        Ok(imported)
    }
}

pub(crate) fn insert_event(
    connection: &rusqlite::Connection,
    event: &ActivityEventRecord,
) -> Result<usize, AppError> {
    Ok(connection.execute(
        "INSERT OR IGNORE INTO project_activity_events (\
            id, project_id, source, event_type, summary, occurred_at, external_id, \
            metadata_json, created_at\
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            event.id,
            event.project_id,
            event.source,
            event.event_type,
            event.summary,
            event.occurred_at,
            event.external_id,
            event.metadata_json,
            event.created_at,
        ],
    )?)
}

fn activity_from_row(row: &Row<'_>) -> rusqlite::Result<ActivityEventRecord> {
    Ok(ActivityEventRecord {
        id: row.get(0)?,
        project_id: row.get(1)?,
        source: row.get(2)?,
        event_type: row.get(3)?,
        summary: row.get(4)?,
        occurred_at: row.get(5)?,
        external_id: row.get(6)?,
        metadata_json: row.get(7)?,
        created_at: row.get(8)?,
    })
}

pub(crate) fn metadata_value(metadata_json: &str) -> Value {
    serde_json::from_str(metadata_json).unwrap_or_else(|_| Value::Object(Default::default()))
}
