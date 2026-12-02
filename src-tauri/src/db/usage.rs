use rusqlite::{params, Row};
use uuid::Uuid;

use crate::db::resources::{insert_history, validate_resource_id, NewHistoryEvent};
use crate::db::AppDatabase;
use crate::error::{AppError, AppErrorCode};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UsageRecord {
    pub(crate) id: String,
    pub(crate) resource_id: String,
    pub(crate) allowance_id: String,
    pub(crate) amount: String,
    pub(crate) unit: String,
    pub(crate) stated_remaining_amount: Option<String>,
    pub(crate) recorded_at: String,
    pub(crate) source: String,
    pub(crate) notes: String,
    pub(crate) created_at: String,
}

/// A user-stated balance adjustment recorded with manual usage. It is applied in
/// the same transaction as the append-only usage record.
pub(crate) struct UsageBalanceAdjustment<'a> {
    pub(crate) remaining_amount: &'a str,
    pub(crate) base_status: &'a str,
    pub(crate) updated_at: &'a str,
}

pub(crate) struct UsageRepository<'a> {
    database: &'a AppDatabase,
}

impl<'a> UsageRepository<'a> {
    pub(crate) fn new(database: &'a AppDatabase) -> Self {
        Self { database }
    }

    pub(crate) fn create(
        &self,
        record: &UsageRecord,
        adjustment: Option<&UsageBalanceAdjustment<'_>>,
        event: &NewHistoryEvent<'_>,
    ) -> Result<(), AppError> {
        validate_resource_id(&record.resource_id)?;
        validate_usage_id(&record.id)?;
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        transaction.execute(
            "INSERT INTO usage_records (\
                id, resource_id, allowance_id, amount, unit, stated_remaining_amount, \
                recorded_at, source, notes, created_at\
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                record.id,
                record.resource_id,
                record.allowance_id,
                record.amount,
                record.unit,
                record.stated_remaining_amount,
                record.recorded_at,
                record.source,
                record.notes,
                record.created_at,
            ],
        )?;
        if let Some(adjustment) = adjustment {
            let affected = transaction.execute(
                "UPDATE allowances SET remaining_amount = ?3, allowance_status = ?4, \
                    updated_at = ?5 \
                 WHERE id = ?1 AND resource_id = ?2",
                params![
                    record.allowance_id,
                    record.resource_id,
                    adjustment.remaining_amount,
                    adjustment.base_status,
                    adjustment.updated_at,
                ],
            )?;
            if affected != 1 {
                return Err(invalid_usage("allowance could not be updated"));
            }
        }
        insert_history(&transaction, &record.resource_id, event)?;
        transaction.commit()?;
        Ok(())
    }

    pub(crate) fn list_for_resource(
        &self,
        resource_id: &str,
    ) -> Result<Vec<UsageRecord>, AppError> {
        validate_resource_id(resource_id)?;
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {USAGE_COLUMNS} FROM usage_records WHERE resource_id = ?1 \
             ORDER BY recorded_at, rowid"
        ))?;
        let rows = statement.query_map(params![resource_id], usage_from_row)?;
        let mut records = Vec::new();
        for record in rows {
            records.push(record?);
        }
        Ok(records)
    }

    pub(crate) fn list_for_allowance(
        &self,
        resource_id: &str,
        allowance_id: &str,
    ) -> Result<Vec<UsageRecord>, AppError> {
        validate_resource_id(resource_id)?;
        validate_usage_allowance_id(allowance_id)?;
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {USAGE_COLUMNS} FROM usage_records \
             WHERE resource_id = ?1 AND allowance_id = ?2 ORDER BY recorded_at, rowid"
        ))?;
        let rows = statement.query_map(params![resource_id, allowance_id], usage_from_row)?;
        let mut records = Vec::new();
        for record in rows {
            records.push(record?);
        }
        Ok(records)
    }

    pub(crate) fn list_all(&self) -> Result<Vec<UsageRecord>, AppError> {
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {USAGE_COLUMNS} FROM usage_records \
             ORDER BY resource_id, recorded_at, rowid"
        ))?;
        let rows = statement.query_map([], usage_from_row)?;
        let mut records = Vec::new();
        for record in rows {
            records.push(record?);
        }
        Ok(records)
    }
}

const USAGE_COLUMNS: &str =
    "id, resource_id, allowance_id, amount, unit, stated_remaining_amount, \
    recorded_at, source, notes, created_at";

fn usage_from_row(row: &Row<'_>) -> rusqlite::Result<UsageRecord> {
    Ok(UsageRecord {
        id: row.get(0)?,
        resource_id: row.get(1)?,
        allowance_id: row.get(2)?,
        amount: row.get(3)?,
        unit: row.get(4)?,
        stated_remaining_amount: row.get(5)?,
        recorded_at: row.get(6)?,
        source: row.get(7)?,
        notes: row.get(8)?,
        created_at: row.get(9)?,
    })
}

pub(crate) fn new_usage_id() -> String {
    Uuid::new_v4().to_string()
}

fn validate_usage_id(usage_id: &str) -> Result<(), AppError> {
    let parsed = Uuid::parse_str(usage_id).map_err(|_| invalid_usage("invalid usage record ID"))?;
    if parsed.to_string() != usage_id {
        return Err(invalid_usage("invalid usage record ID"));
    }
    Ok(())
}

fn validate_usage_allowance_id(allowance_id: &str) -> Result<(), AppError> {
    let parsed =
        Uuid::parse_str(allowance_id).map_err(|_| invalid_usage("invalid allowance ID"))?;
    if parsed.to_string() != allowance_id {
        return Err(invalid_usage("invalid allowance ID"));
    }
    Ok(())
}

fn invalid_usage(message: impl Into<String>) -> AppError {
    AppError::new(AppErrorCode::InvalidResource, message)
}
