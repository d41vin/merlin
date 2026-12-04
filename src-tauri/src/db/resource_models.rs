use rusqlite::{params, OptionalExtension, Row};
use uuid::Uuid;

use crate::db::resources::{insert_history, validate_resource_id, NewHistoryEvent};
use crate::db::AppDatabase;
use crate::error::{AppError, AppErrorCode};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResourceModelRecord {
    pub(crate) id: String,
    pub(crate) resource_id: String,
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) pricing_note: String,
    pub(crate) active: bool,
    pub(crate) created_at: String,
    pub(crate) updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ModelProjectAssociationRecord {
    pub(crate) id: String,
    pub(crate) model_id: String,
    pub(crate) project_id: String,
    pub(crate) project_name: String,
    pub(crate) relationship: String,
    pub(crate) notes: String,
    pub(crate) created_at: String,
    pub(crate) updated_at: String,
}

pub(crate) struct ResourceModelsRepository<'a> {
    database: &'a AppDatabase,
}

impl<'a> ResourceModelsRepository<'a> {
    pub(crate) fn new(database: &'a AppDatabase) -> Self {
        Self { database }
    }

    pub(crate) fn list_for_resource(
        &self,
        resource_id: &str,
    ) -> Result<Vec<ResourceModelRecord>, AppError> {
        validate_resource_id(resource_id)?;
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {MODEL_COLUMNS} FROM resource_models WHERE resource_id = ?1 \
             ORDER BY active DESC, name COLLATE NOCASE, id"
        ))?;
        let rows = statement.query_map(params![resource_id], model_from_row)?;
        let mut models = Vec::new();
        for model in rows {
            models.push(model?);
        }
        Ok(models)
    }

    pub(crate) fn get(
        &self,
        resource_id: &str,
        model_id: &str,
    ) -> Result<Option<ResourceModelRecord>, AppError> {
        validate_resource_id(resource_id)?;
        validate_model_id(model_id)?;
        let connection = self.database.lock()?;
        Ok(connection
            .query_row(
                &format!(
                    "SELECT {MODEL_COLUMNS} FROM resource_models \
                     WHERE id = ?1 AND resource_id = ?2"
                ),
                params![model_id, resource_id],
                model_from_row,
            )
            .optional()?)
    }

    pub(crate) fn create(
        &self,
        model: &ResourceModelRecord,
        event: &NewHistoryEvent<'_>,
    ) -> Result<(), AppError> {
        validate_resource_id(&model.resource_id)?;
        validate_model_id(&model.id)?;
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        transaction.execute(
            "INSERT INTO resource_models (\
                id, resource_id, name, description, pricing_note, active, created_at, updated_at\
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                model.id,
                model.resource_id,
                model.name,
                model.description,
                model.pricing_note,
                model.active,
                model.created_at,
                model.updated_at,
            ],
        )?;
        insert_history(&transaction, &model.resource_id, event)?;
        transaction.commit()?;
        Ok(())
    }

    pub(crate) fn update(
        &self,
        model: &ResourceModelRecord,
        event: &NewHistoryEvent<'_>,
    ) -> Result<bool, AppError> {
        validate_resource_id(&model.resource_id)?;
        validate_model_id(&model.id)?;
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        let affected = transaction.execute(
            "UPDATE resource_models SET name = ?3, description = ?4, pricing_note = ?5, \
                updated_at = ?6 WHERE id = ?1 AND resource_id = ?2",
            params![
                model.id,
                model.resource_id,
                model.name,
                model.description,
                model.pricing_note,
                model.updated_at,
            ],
        )?;
        if affected == 1 {
            insert_history(&transaction, &model.resource_id, event)?;
        }
        transaction.commit()?;
        Ok(affected == 1)
    }

    pub(crate) fn set_active(
        &self,
        resource_id: &str,
        model_id: &str,
        active: bool,
        updated_at: &str,
        event: &NewHistoryEvent<'_>,
    ) -> Result<bool, AppError> {
        validate_resource_id(resource_id)?;
        validate_model_id(model_id)?;
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        let affected = transaction.execute(
            "UPDATE resource_models SET active = ?3, updated_at = ?4 \
             WHERE id = ?1 AND resource_id = ?2",
            params![model_id, resource_id, active, updated_at],
        )?;
        if affected == 1 {
            insert_history(&transaction, resource_id, event)?;
        }
        transaction.commit()?;
        Ok(affected == 1)
    }

    pub(crate) fn list_associations_for_resource(
        &self,
        resource_id: &str,
    ) -> Result<Vec<ModelProjectAssociationRecord>, AppError> {
        validate_resource_id(resource_id)?;
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(
            "SELECT a.id, a.model_id, a.project_id, p.name, a.relationship, a.notes, \
                a.created_at, a.updated_at \
             FROM resource_model_project_associations a \
             JOIN resource_models m ON m.id = a.model_id \
             JOIN projects p ON p.id = a.project_id \
             WHERE m.resource_id = ?1 \
             ORDER BY p.name COLLATE NOCASE, a.id",
        )?;
        let rows = statement.query_map(params![resource_id], association_from_row)?;
        let mut associations = Vec::new();
        for association in rows {
            associations.push(association?);
        }
        Ok(associations)
    }

    pub(crate) fn get_association(
        &self,
        model_id: &str,
        association_id: &str,
    ) -> Result<Option<ModelProjectAssociationRecord>, AppError> {
        validate_model_id(model_id)?;
        validate_association_id(association_id)?;
        let connection = self.database.lock()?;
        Ok(connection
            .query_row(
                ASSOCIATION_BY_ID_QUERY,
                params![association_id, model_id],
                association_from_row,
            )
            .optional()?)
    }

    pub(crate) fn find_association_for_project(
        &self,
        model_id: &str,
        project_id: &str,
    ) -> Result<Option<ModelProjectAssociationRecord>, AppError> {
        validate_model_id(model_id)?;
        validate_project_id_for_association(project_id)?;
        let connection = self.database.lock()?;
        Ok(connection
            .query_row(
                ASSOCIATION_BY_MODEL_PROJECT_QUERY,
                params![model_id, project_id],
                association_from_row,
            )
            .optional()?)
    }

    /// Inserts a descriptive association unless the model/project pair already exists.
    /// The unique index is the final dedupe guard.
    pub(crate) fn add_association(
        &self,
        resource_id: &str,
        association: &ModelProjectAssociationRecord,
        event: &NewHistoryEvent<'_>,
    ) -> Result<(ModelProjectAssociationRecord, bool), AppError> {
        validate_resource_id(resource_id)?;
        validate_model_id(&association.model_id)?;
        validate_project_id_for_association(&association.project_id)?;
        validate_association_id(&association.id)?;
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        let existing = transaction
            .query_row(
                ASSOCIATION_BY_MODEL_PROJECT_QUERY,
                params![association.model_id, association.project_id],
                association_from_row,
            )
            .optional()?;
        if let Some(existing) = existing {
            return Ok((existing, false));
        }
        transaction.execute(
            "INSERT INTO resource_model_project_associations (\
                id, model_id, project_id, relationship, notes, created_at, updated_at\
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                association.id,
                association.model_id,
                association.project_id,
                association.relationship,
                association.notes,
                association.created_at,
                association.updated_at,
            ],
        )?;
        insert_history(&transaction, resource_id, event)?;
        transaction.commit()?;
        Ok((association.clone(), true))
    }

    pub(crate) fn update_association(
        &self,
        resource_id: &str,
        model_id: &str,
        association_id: &str,
        update: &AssociationUpdate<'_>,
        event: &NewHistoryEvent<'_>,
    ) -> Result<bool, AppError> {
        validate_resource_id(resource_id)?;
        validate_model_id(model_id)?;
        validate_association_id(association_id)?;
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        let affected = transaction.execute(
            "UPDATE resource_model_project_associations \
             SET relationship = ?3, notes = ?4, updated_at = ?5 \
             WHERE id = ?1 AND model_id = ?2",
            params![
                association_id,
                model_id,
                update.relationship,
                update.notes,
                update.updated_at
            ],
        )?;
        if affected == 1 {
            insert_history(&transaction, resource_id, event)?;
        }
        transaction.commit()?;
        Ok(affected == 1)
    }

    pub(crate) fn remove_association(
        &self,
        resource_id: &str,
        model_id: &str,
        association_id: &str,
        event: &NewHistoryEvent<'_>,
    ) -> Result<bool, AppError> {
        validate_resource_id(resource_id)?;
        validate_model_id(model_id)?;
        validate_association_id(association_id)?;
        let mut connection = self.database.lock()?;
        let transaction = connection.transaction()?;
        let affected = transaction.execute(
            "DELETE FROM resource_model_project_associations WHERE id = ?1 AND model_id = ?2",
            params![association_id, model_id],
        )?;
        if affected == 1 {
            insert_history(&transaction, resource_id, event)?;
        }
        transaction.commit()?;
        Ok(affected == 1)
    }
}

const MODEL_COLUMNS: &str =
    "id, resource_id, name, description, pricing_note, active, created_at, updated_at";

const ASSOCIATION_BY_ID_QUERY: &str =
    "SELECT a.id, a.model_id, a.project_id, p.name, a.relationship, a.notes, \
        a.created_at, a.updated_at \
     FROM resource_model_project_associations a \
     JOIN projects p ON p.id = a.project_id \
     WHERE a.id = ?1 AND a.model_id = ?2";

const ASSOCIATION_BY_MODEL_PROJECT_QUERY: &str =
    "SELECT a.id, a.model_id, a.project_id, p.name, a.relationship, a.notes, \
        a.created_at, a.updated_at \
     FROM resource_model_project_associations a \
     JOIN projects p ON p.id = a.project_id \
     WHERE a.model_id = ?1 AND a.project_id = ?2";

#[derive(Debug, Clone, Copy)]
pub(crate) struct AssociationUpdate<'a> {
    pub(crate) relationship: &'a str,
    pub(crate) notes: &'a str,
    pub(crate) updated_at: &'a str,
}

fn model_from_row(row: &Row<'_>) -> rusqlite::Result<ResourceModelRecord> {
    Ok(ResourceModelRecord {
        id: row.get(0)?,
        resource_id: row.get(1)?,
        name: row.get(2)?,
        description: row.get(3)?,
        pricing_note: row.get(4)?,
        active: row.get(5)?,
        created_at: row.get(6)?,
        updated_at: row.get(7)?,
    })
}

fn association_from_row(row: &Row<'_>) -> rusqlite::Result<ModelProjectAssociationRecord> {
    Ok(ModelProjectAssociationRecord {
        id: row.get(0)?,
        model_id: row.get(1)?,
        project_id: row.get(2)?,
        project_name: row.get(3)?,
        relationship: row.get(4)?,
        notes: row.get(5)?,
        created_at: row.get(6)?,
        updated_at: row.get(7)?,
    })
}

pub(crate) fn new_model_id() -> String {
    Uuid::new_v4().to_string()
}

pub(crate) fn new_association_id() -> String {
    Uuid::new_v4().to_string()
}

pub(crate) fn validate_model_id(model_id: &str) -> Result<(), AppError> {
    let parsed = Uuid::parse_str(model_id)
        .map_err(|_| AppError::new(AppErrorCode::InvalidResource, "invalid model ID"))?;
    if parsed.to_string() != model_id {
        return Err(AppError::new(
            AppErrorCode::InvalidResource,
            "invalid model ID",
        ));
    }
    Ok(())
}

pub(crate) fn validate_association_id(association_id: &str) -> Result<(), AppError> {
    let parsed = Uuid::parse_str(association_id)
        .map_err(|_| AppError::new(AppErrorCode::InvalidResource, "invalid association ID"))?;
    if parsed.to_string() != association_id {
        return Err(AppError::new(
            AppErrorCode::InvalidResource,
            "invalid association ID",
        ));
    }
    Ok(())
}

pub(crate) fn validate_project_id_for_association(project_id: &str) -> Result<(), AppError> {
    let parsed = Uuid::parse_str(project_id)
        .map_err(|_| AppError::new(AppErrorCode::InvalidResource, "invalid project ID"))?;
    if parsed.to_string() != project_id {
        return Err(AppError::new(
            AppErrorCode::InvalidResource,
            "invalid project ID",
        ));
    }
    Ok(())
}
