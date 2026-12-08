use rusqlite::{params, OptionalExtension, Row};
use uuid::Uuid;

use crate::db::AppDatabase;
use crate::error::{AppError, AppErrorCode};

pub(crate) const OWNER_PROJECT: &str = "project";
pub(crate) const OWNER_RESOURCE: &str = "resource";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LaunchActionRecord {
    pub(crate) id: String,
    pub(crate) owner_type: String,
    pub(crate) owner_id: String,
    pub(crate) name: String,
    pub(crate) action_kind: String,
    pub(crate) enabled: bool,
    pub(crate) executable_path: Option<String>,
    pub(crate) arguments_json: String,
    pub(crate) working_directory: Option<String>,
    pub(crate) url: Option<String>,
    pub(crate) folder_path: Option<String>,
    pub(crate) created_at: String,
    pub(crate) updated_at: String,
}

/// Non-secret per-owner route presence. Only counts are loaded; no configuration
/// is read for the readiness derivation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LaunchRoutePresence {
    pub(crate) owner_id: String,
    pub(crate) action_count: u32,
    pub(crate) enabled_count: u32,
}

pub(crate) struct LaunchActionsRepository<'a> {
    database: &'a AppDatabase,
}

impl<'a> LaunchActionsRepository<'a> {
    pub(crate) fn new(database: &'a AppDatabase) -> Self {
        Self { database }
    }

    pub(crate) fn list(
        &self,
        owner_type: &str,
        owner_id: &str,
    ) -> Result<Vec<LaunchActionRecord>, AppError> {
        validate_owner(owner_type, owner_id)?;
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {LAUNCH_ACTION_COLUMNS} FROM launch_actions \
             WHERE owner_type = ?1 AND owner_id = ?2 \
             ORDER BY name COLLATE NOCASE, id"
        ))?;
        let rows = statement.query_map(params![owner_type, owner_id], launch_action_from_row)?;
        let mut actions = Vec::new();
        for action in rows {
            actions.push(action?);
        }
        Ok(actions)
    }

    pub(crate) fn list_route_presence(
        &self,
        owner_type: &str,
    ) -> Result<Vec<LaunchRoutePresence>, AppError> {
        validate_owner_type(owner_type)?;
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(
            "SELECT owner_id, count(*), sum(enabled) FROM launch_actions \
             WHERE owner_type = ?1 GROUP BY owner_id",
        )?;
        let rows = statement.query_map(params![owner_type], |row| {
            Ok(LaunchRoutePresence {
                owner_id: row.get(0)?,
                action_count: row.get(1)?,
                enabled_count: row.get(2)?,
            })
        })?;
        let mut presence = Vec::new();
        for entry in rows {
            presence.push(entry?);
        }
        Ok(presence)
    }

    pub(crate) fn get(&self, action_id: &str) -> Result<Option<LaunchActionRecord>, AppError> {
        validate_action_id(action_id)?;
        let connection = self.database.lock()?;
        Ok(connection
            .query_row(
                &format!("SELECT {LAUNCH_ACTION_COLUMNS} FROM launch_actions WHERE id = ?1"),
                params![action_id],
                launch_action_from_row,
            )
            .optional()?)
    }

    pub(crate) fn insert(&self, action: &LaunchActionRecord) -> Result<(), AppError> {
        validate_action_id(&action.id)?;
        validate_owner(&action.owner_type, &action.owner_id)?;
        let connection = self.database.lock()?;
        connection.execute(
            "INSERT INTO launch_actions (\
                id, owner_type, owner_id, name, action_kind, enabled, executable_path, \
                arguments_json, working_directory, url, folder_path, created_at, updated_at\
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                action.id,
                action.owner_type,
                action.owner_id,
                action.name,
                action.action_kind,
                action.enabled,
                action.executable_path,
                action.arguments_json,
                action.working_directory,
                action.url,
                action.folder_path,
                action.created_at,
                action.updated_at,
            ],
        )?;
        Ok(())
    }

    pub(crate) fn update(
        &self,
        action_id: &str,
        action: &LaunchActionRecord,
    ) -> Result<bool, AppError> {
        validate_action_id(action_id)?;
        let connection = self.database.lock()?;
        let affected = connection.execute(
            "UPDATE launch_actions SET \
                name = ?2, action_kind = ?3, executable_path = ?4, arguments_json = ?5, \
                working_directory = ?6, url = ?7, folder_path = ?8, enabled = ?9, \
                updated_at = ?10 \
             WHERE id = ?1",
            params![
                action_id,
                action.name,
                action.action_kind,
                action.executable_path,
                action.arguments_json,
                action.working_directory,
                action.url,
                action.folder_path,
                action.enabled,
                action.updated_at,
            ],
        )?;
        Ok(affected == 1)
    }

    pub(crate) fn set_enabled(
        &self,
        action_id: &str,
        enabled: bool,
        updated_at: &str,
    ) -> Result<bool, AppError> {
        validate_action_id(action_id)?;
        let connection = self.database.lock()?;
        let affected = connection.execute(
            "UPDATE launch_actions SET enabled = ?2, updated_at = ?3 WHERE id = ?1",
            params![action_id, enabled, updated_at],
        )?;
        Ok(affected == 1)
    }

    pub(crate) fn delete(&self, action_id: &str) -> Result<bool, AppError> {
        validate_action_id(action_id)?;
        let connection = self.database.lock()?;
        let affected = connection.execute(
            "DELETE FROM launch_actions WHERE id = ?1",
            params![action_id],
        )?;
        Ok(affected == 1)
    }
}

const LAUNCH_ACTION_COLUMNS: &str = "id, owner_type, owner_id, name, action_kind, enabled, \
    executable_path, arguments_json, working_directory, url, folder_path, created_at, updated_at";

fn launch_action_from_row(row: &Row<'_>) -> rusqlite::Result<LaunchActionRecord> {
    Ok(LaunchActionRecord {
        id: row.get(0)?,
        owner_type: row.get(1)?,
        owner_id: row.get(2)?,
        name: row.get(3)?,
        action_kind: row.get(4)?,
        enabled: row.get(5)?,
        executable_path: row.get(6)?,
        arguments_json: row.get(7)?,
        working_directory: row.get(8)?,
        url: row.get(9)?,
        folder_path: row.get(10)?,
        created_at: row.get(11)?,
        updated_at: row.get(12)?,
    })
}

fn validate_owner_type(owner_type: &str) -> Result<(), AppError> {
    if owner_type == OWNER_PROJECT || owner_type == OWNER_RESOURCE {
        return Ok(());
    }
    Err(AppError::database())
}

fn validate_owner(owner_type: &str, owner_id: &str) -> Result<(), AppError> {
    match owner_type {
        OWNER_PROJECT => validate_project_id(owner_id),
        OWNER_RESOURCE => validate_resource_id(owner_id),
        _ => Err(AppError::database()),
    }
}

fn validate_action_id(action_id: &str) -> Result<(), AppError> {
    let parsed = Uuid::parse_str(action_id)
        .map_err(|_| AppError::new(AppErrorCode::InvalidLaunch, "invalid launch action ID"))?;
    if parsed.to_string() != action_id {
        return Err(AppError::new(
            AppErrorCode::InvalidLaunch,
            "invalid launch action ID",
        ));
    }
    Ok(())
}

fn validate_project_id(project_id: &str) -> Result<(), AppError> {
    let parsed = Uuid::parse_str(project_id)
        .map_err(|_| AppError::new(AppErrorCode::InvalidProject, "invalid project ID"))?;
    if parsed.to_string() != project_id {
        return Err(AppError::new(
            AppErrorCode::InvalidProject,
            "invalid project ID",
        ));
    }
    Ok(())
}

fn validate_resource_id(resource_id: &str) -> Result<(), AppError> {
    let parsed = Uuid::parse_str(resource_id)
        .map_err(|_| AppError::new(AppErrorCode::InvalidResource, "invalid resource ID"))?;
    if parsed.to_string() != resource_id {
        return Err(AppError::new(
            AppErrorCode::InvalidResource,
            "invalid resource ID",
        ));
    }
    Ok(())
}
