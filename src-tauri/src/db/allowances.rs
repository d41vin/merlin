use rusqlite::{params, OptionalExtension, Row};
use uuid::Uuid;

use crate::db::resources::{insert_history, validate_resource_id, NewHistoryEvent};
use crate::db::AppDatabase;
use crate::error::{AppError, AppErrorCode};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AllowanceRecord {
    pub(crate) id: String,
    pub(crate) resource_id: String,
    pub(crate) account_id: Option<String>,
    pub(crate) overrides_allowance_id: Option<String>,
    pub(crate) name: String,
    pub(crate) scope: String,
    pub(crate) initial_amount: Option<String>,
    pub(crate) consumed_amount: Option<String>,
    pub(crate) remaining_amount: Option<String>,
    pub(crate) unit: String,
    pub(crate) reset_type: String,
    pub(crate) reset_at: Option<String>,
    pub(crate) expires_at: Option<String>,
    pub(crate) allowance_status: String,
    pub(crate) last_verified_at: Option<String>,
    pub(crate) verification_source: Option<String>,
    pub(crate) aggregation_group: Option<String>,
    pub(crate) aggregation_basis: Option<String>,
    pub(crate) notes: String,
    pub(crate) created_at: String,
    pub(crate) updated_at: String,
}

pub(crate) struct AllowancesRepository<'a> {
    database: &'a AppDatabase,
}

impl<'a> AllowancesRepository<'a> {
    pub(crate) fn new(database: &'a AppDatabase) -> Self {
        Self { database }
    }

    pub(crate) fn get(
        &self,
        resource_id: &str,
        allowance_id: &str,
    ) -> Result<Option<AllowanceRecord>, AppError> {
        validate_resource_id(resource_id)?;
        validate_allowance_id(allowance_id)?;
        let connection = self.database.lock()?;
        Ok(connection
            .query_row(
                &format!(
                    "SELECT {ALLOWANCE_COLUMNS} FROM allowances \
                     WHERE id = ?1 AND resource_id = ?2"
                ),
                params![allowance_id, resource_id],
                allowance_from_row,
            )
            .optional()?)
    }

    pub(crate) fn list_for_resource(
        &self,
        resource_id: &str,
    ) -> Result<Vec<AllowanceRecord>, AppError> {
        validate_resource_id(resource_id)?;
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {ALLOWANCE_COLUMNS} FROM allowances WHERE resource_id = ?1 \
             ORDER BY CASE scope WHEN 'resource_shared' THEN 0 ELSE 1 END, \
             name COLLATE NOCASE, id"
        ))?;
        let rows = statement.query_map(params![resource_id], allowance_from_row)?;
        let mut allowances = Vec::new();
        for allowance in rows {
            allowances.push(allowance?);
        }
        Ok(allowances)
    }

    pub(crate) fn list_all(&self) -> Result<Vec<AllowanceRecord>, AppError> {
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {ALLOWANCE_COLUMNS} FROM allowances \
             ORDER BY resource_id, CASE scope WHEN 'resource_shared' THEN 0 ELSE 1 END, \
             name COLLATE NOCASE, id"
        ))?;
        let rows = statement.query_map([], allowance_from_row)?;
        let mut allowances = Vec::new();
        for allowance in rows {
            allowances.push(allowance?);
        }
        Ok(allowances)
    }

    pub(crate) fn create(
        &self,
        allowance: &AllowanceRecord,
        event: &NewHistoryEvent<'_>,
    ) -> Result<(), AppError> {
        validate_resource_id(&allowance.resource_id)?;
        validate_allowance_id(&allowance.id)?;
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        transaction.execute(
            "INSERT INTO allowances (\
                id, resource_id, account_id, overrides_allowance_id, name, scope, \
                initial_amount, consumed_amount, remaining_amount, unit, reset_type, reset_at, \
                expires_at, allowance_status, last_verified_at, verification_source, \
                aggregation_group, aggregation_basis, notes, created_at, updated_at\
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, \
                ?16, ?17, ?18, ?19, ?20, ?21)",
            params![
                allowance.id,
                allowance.resource_id,
                allowance.account_id,
                allowance.overrides_allowance_id,
                allowance.name,
                allowance.scope,
                allowance.initial_amount,
                allowance.consumed_amount,
                allowance.remaining_amount,
                allowance.unit,
                allowance.reset_type,
                allowance.reset_at,
                allowance.expires_at,
                allowance.allowance_status,
                allowance.last_verified_at,
                allowance.verification_source,
                allowance.aggregation_group,
                allowance.aggregation_basis,
                allowance.notes,
                allowance.created_at,
                allowance.updated_at,
            ],
        )?;
        insert_history(&transaction, &allowance.resource_id, event)?;
        transaction.commit()?;
        Ok(())
    }

    pub(crate) fn update(
        &self,
        allowance: &AllowanceRecord,
        event: &NewHistoryEvent<'_>,
    ) -> Result<bool, AppError> {
        validate_resource_id(&allowance.resource_id)?;
        validate_allowance_id(&allowance.id)?;
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        let affected = transaction.execute(
            "UPDATE allowances SET account_id = ?3, overrides_allowance_id = ?4, name = ?5, \
                scope = ?6, initial_amount = ?7, consumed_amount = ?8, remaining_amount = ?9, \
                unit = ?10, reset_type = ?11, reset_at = ?12, expires_at = ?13, \
                aggregation_group = ?14, aggregation_basis = ?15, notes = ?16, \
                allowance_status = ?17, updated_at = ?18 \
             WHERE id = ?1 AND resource_id = ?2",
            params![
                allowance.id,
                allowance.resource_id,
                allowance.account_id,
                allowance.overrides_allowance_id,
                allowance.name,
                allowance.scope,
                allowance.initial_amount,
                allowance.consumed_amount,
                allowance.remaining_amount,
                allowance.unit,
                allowance.reset_type,
                allowance.reset_at,
                allowance.expires_at,
                allowance.aggregation_group,
                allowance.aggregation_basis,
                allowance.notes,
                allowance.allowance_status,
                allowance.updated_at,
            ],
        )?;
        if affected == 1 {
            insert_history(&transaction, &allowance.resource_id, event)?;
        }
        transaction.commit()?;
        Ok(affected == 1)
    }

    pub(crate) fn set_status(
        &self,
        resource_id: &str,
        allowance_id: &str,
        status: &str,
        updated_at: &str,
        event: &NewHistoryEvent<'_>,
    ) -> Result<bool, AppError> {
        validate_resource_id(resource_id)?;
        validate_allowance_id(allowance_id)?;
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        let affected = transaction.execute(
            "UPDATE allowances SET allowance_status = ?3, updated_at = ?4 \
             WHERE id = ?1 AND resource_id = ?2",
            params![allowance_id, resource_id, status, updated_at],
        )?;
        if affected == 1 {
            insert_history(&transaction, resource_id, event)?;
        }
        transaction.commit()?;
        Ok(affected == 1)
    }

    /// Applies an explicit user verification. This is the only repository path
    /// that sets Verified or advances last_verified_at.
    pub(crate) fn apply_verification(
        &self,
        resource_id: &str,
        allowance_id: &str,
        values: &VerificationValues<'_>,
        event: &NewHistoryEvent<'_>,
    ) -> Result<bool, AppError> {
        validate_resource_id(resource_id)?;
        validate_allowance_id(allowance_id)?;
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        let affected = transaction.execute(
            "UPDATE allowances SET initial_amount = ?3, consumed_amount = ?4, \
                remaining_amount = ?5, allowance_status = 'verified', \
                last_verified_at = ?6, verification_source = 'user', updated_at = ?7 \
             WHERE id = ?1 AND resource_id = ?2",
            params![
                allowance_id,
                resource_id,
                values.initial_amount,
                values.consumed_amount,
                values.remaining_amount,
                values.verified_at,
                values.updated_at,
            ],
        )?;
        if affected == 1 {
            insert_history(&transaction, resource_id, event)?;
        }
        transaction.commit()?;
        Ok(affected == 1)
    }
}

pub(crate) struct VerificationValues<'a> {
    pub(crate) initial_amount: Option<&'a str>,
    pub(crate) consumed_amount: Option<&'a str>,
    pub(crate) remaining_amount: &'a str,
    pub(crate) verified_at: &'a str,
    pub(crate) updated_at: &'a str,
}

const ALLOWANCE_COLUMNS: &str =
    "id, resource_id, account_id, overrides_allowance_id, name, scope, \
    initial_amount, consumed_amount, remaining_amount, unit, reset_type, reset_at, expires_at, \
    allowance_status, last_verified_at, verification_source, aggregation_group, aggregation_basis, \
    notes, created_at, updated_at";

fn allowance_from_row(row: &Row<'_>) -> rusqlite::Result<AllowanceRecord> {
    Ok(AllowanceRecord {
        id: row.get(0)?,
        resource_id: row.get(1)?,
        account_id: row.get(2)?,
        overrides_allowance_id: row.get(3)?,
        name: row.get(4)?,
        scope: row.get(5)?,
        initial_amount: row.get(6)?,
        consumed_amount: row.get(7)?,
        remaining_amount: row.get(8)?,
        unit: row.get(9)?,
        reset_type: row.get(10)?,
        reset_at: row.get(11)?,
        expires_at: row.get(12)?,
        allowance_status: row.get(13)?,
        last_verified_at: row.get(14)?,
        verification_source: row.get(15)?,
        aggregation_group: row.get(16)?,
        aggregation_basis: row.get(17)?,
        notes: row.get(18)?,
        created_at: row.get(19)?,
        updated_at: row.get(20)?,
    })
}

pub(crate) fn new_allowance_id() -> String {
    Uuid::new_v4().to_string()
}

fn validate_allowance_id(allowance_id: &str) -> Result<(), AppError> {
    let parsed = Uuid::parse_str(allowance_id)
        .map_err(|_| AppError::new(AppErrorCode::InvalidResource, "invalid allowance ID"))?;
    if parsed.to_string() != allowance_id {
        return Err(AppError::new(
            AppErrorCode::InvalidResource,
            "invalid allowance ID",
        ));
    }
    Ok(())
}
