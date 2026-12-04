use rusqlite::{params, OptionalExtension, Row};
use uuid::Uuid;

use crate::db::activity::{insert_event, ActivityEventRecord};
use crate::db::projects::validate_project_id;
use crate::db::resources::{insert_history, validate_resource_id, NewHistoryEvent};
use crate::db::AppDatabase;
use crate::error::{AppError, AppErrorCode};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResourceAllocationRecord {
    pub(crate) id: String,
    pub(crate) resource_id: String,
    pub(crate) project_id: String,
    pub(crate) allocated_at: String,
    pub(crate) notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ProjectAllocationRow {
    pub(crate) allocation: ResourceAllocationRecord,
    pub(crate) resource_name: String,
    pub(crate) resource_category: String,
    pub(crate) resource_ownership: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResourceProjectAllocationRow {
    pub(crate) id: String,
    pub(crate) resource_id: String,
    pub(crate) project_id: String,
    pub(crate) project_name: String,
    pub(crate) allocated_at: String,
    pub(crate) notes: String,
}

pub(crate) struct ResourceAllocationsRepository<'a> {
    database: &'a AppDatabase,
}

impl<'a> ResourceAllocationsRepository<'a> {
    pub(crate) fn new(database: &'a AppDatabase) -> Self {
        Self { database }
    }

    /// Inserts the join, its one factual allocation activity event, and its
    /// content-free resource-history event atomically. A duplicate pair returns
    /// the existing row without a second event.
    pub(crate) fn allocate(
        &self,
        allocation: &ResourceAllocationRecord,
        activity: &ActivityEventRecord,
        history: &NewHistoryEvent<'_>,
    ) -> Result<(ResourceAllocationRecord, bool), AppError> {
        validate_allocation(allocation)?;
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        let inserted = transaction.execute(
            "INSERT INTO resource_project_allocations (\
                id, resource_id, project_id, allocated_at, notes\
             ) VALUES (?1, ?2, ?3, ?4, ?5) \
             ON CONFLICT(resource_id, project_id) DO NOTHING",
            params![
                allocation.id,
                allocation.resource_id,
                allocation.project_id,
                allocation.allocated_at,
                allocation.notes,
            ],
        )?;
        if inserted == 1 {
            insert_event(&transaction, activity)?;
            insert_history(&transaction, &allocation.resource_id, history)?;
        }
        let stored = transaction.query_row(
            &format!(
                "SELECT {ALLOCATION_COLUMNS} FROM resource_project_allocations \
                 WHERE resource_id = ?1 AND project_id = ?2"
            ),
            params![allocation.resource_id, allocation.project_id],
            allocation_from_row,
        )?;
        transaction.commit()?;
        Ok((stored, inserted == 1))
    }

    pub(crate) fn unallocate(
        &self,
        project_id: &str,
        resource_id: &str,
        event: &NewHistoryEvent<'_>,
    ) -> Result<bool, AppError> {
        validate_project_id(project_id)?;
        validate_resource_id(resource_id)?;
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        let affected = transaction.execute(
            "DELETE FROM resource_project_allocations \
             WHERE project_id = ?1 AND resource_id = ?2",
            params![project_id, resource_id],
        )?;
        if affected == 1 {
            insert_history(&transaction, resource_id, event)?;
        }
        transaction.commit()?;
        Ok(affected == 1)
    }

    pub(crate) fn get(
        &self,
        project_id: &str,
        resource_id: &str,
    ) -> Result<Option<ResourceAllocationRecord>, AppError> {
        validate_project_id(project_id)?;
        validate_resource_id(resource_id)?;
        let connection = self.database.lock()?;
        Ok(connection
            .query_row(
                &format!(
                    "SELECT {ALLOCATION_COLUMNS} FROM resource_project_allocations \
                     WHERE project_id = ?1 AND resource_id = ?2"
                ),
                params![project_id, resource_id],
                allocation_from_row,
            )
            .optional()?)
    }

    pub(crate) fn list_for_project(
        &self,
        project_id: &str,
    ) -> Result<Vec<ProjectAllocationRow>, AppError> {
        validate_project_id(project_id)?;
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(
            "SELECT a.id, a.resource_id, a.project_id, a.allocated_at, a.notes, \
                    r.name, r.category, r.ownership_status \
             FROM resource_project_allocations a \
             JOIN resources r ON r.id = a.resource_id \
             WHERE a.project_id = ?1 \
             ORDER BY r.name COLLATE NOCASE, a.id",
        )?;
        let rows = statement.query_map(params![project_id], |row| {
            Ok(ProjectAllocationRow {
                allocation: ResourceAllocationRecord {
                    id: row.get(0)?,
                    resource_id: row.get(1)?,
                    project_id: row.get(2)?,
                    allocated_at: row.get(3)?,
                    notes: row.get(4)?,
                },
                resource_name: row.get(5)?,
                resource_category: row.get(6)?,
                resource_ownership: row.get(7)?,
            })
        })?;
        let mut allocations = Vec::new();
        for allocation in rows {
            allocations.push(allocation?);
        }
        Ok(allocations)
    }

    pub(crate) fn list_for_resource(
        &self,
        resource_id: &str,
    ) -> Result<Vec<ResourceProjectAllocationRow>, AppError> {
        validate_resource_id(resource_id)?;
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(
            "SELECT a.id, a.resource_id, a.project_id, p.name, a.allocated_at, a.notes \
             FROM resource_project_allocations a \
             JOIN projects p ON p.id = a.project_id \
             WHERE a.resource_id = ?1 \
             ORDER BY p.name COLLATE NOCASE, a.id",
        )?;
        let rows = statement.query_map(params![resource_id], |row| {
            Ok(ResourceProjectAllocationRow {
                id: row.get(0)?,
                resource_id: row.get(1)?,
                project_id: row.get(2)?,
                project_name: row.get(3)?,
                allocated_at: row.get(4)?,
                notes: row.get(5)?,
            })
        })?;
        let mut allocations = Vec::new();
        for allocation in rows {
            allocations.push(allocation?);
        }
        Ok(allocations)
    }

    pub(crate) fn count_for_project(&self, project_id: &str) -> Result<usize, AppError> {
        validate_project_id(project_id)?;
        let connection = self.database.lock()?;
        let count: i64 = connection.query_row(
            "SELECT count(*) FROM resource_project_allocations WHERE project_id = ?1",
            params![project_id],
            |row| row.get(0),
        )?;
        Ok(usize::try_from(count).unwrap_or(usize::MAX))
    }

    pub(crate) fn count_for_resource(&self, resource_id: &str) -> Result<usize, AppError> {
        validate_resource_id(resource_id)?;
        let connection = self.database.lock()?;
        let count: i64 = connection.query_row(
            "SELECT count(*) FROM resource_project_allocations WHERE resource_id = ?1",
            params![resource_id],
            |row| row.get(0),
        )?;
        Ok(usize::try_from(count).unwrap_or(usize::MAX))
    }
}

const ALLOCATION_COLUMNS: &str = "id, resource_id, project_id, allocated_at, notes";

fn allocation_from_row(row: &Row<'_>) -> rusqlite::Result<ResourceAllocationRecord> {
    Ok(ResourceAllocationRecord {
        id: row.get(0)?,
        resource_id: row.get(1)?,
        project_id: row.get(2)?,
        allocated_at: row.get(3)?,
        notes: row.get(4)?,
    })
}

fn validate_allocation(allocation: &ResourceAllocationRecord) -> Result<(), AppError> {
    let parsed = Uuid::parse_str(&allocation.id)
        .map_err(|_| AppError::new(AppErrorCode::InvalidResource, "invalid allocation ID"))?;
    if parsed.to_string() != allocation.id {
        return Err(AppError::new(
            AppErrorCode::InvalidResource,
            "invalid allocation ID",
        ));
    }
    validate_project_id(&allocation.project_id)?;
    validate_resource_id(&allocation.resource_id)
}

pub(crate) fn new_allocation_id() -> String {
    Uuid::new_v4().to_string()
}
