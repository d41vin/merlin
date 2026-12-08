use rusqlite::{params, OptionalExtension, Row};
use uuid::Uuid;

use crate::db::AppDatabase;
use crate::error::{AppError, AppErrorCode};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TodoRecord {
    pub(crate) id: String,
    pub(crate) project_id: Option<String>,
    pub(crate) title: String,
    pub(crate) description: String,
    pub(crate) status: String,
    pub(crate) due_at: Option<String>,
    pub(crate) created_at: String,
    pub(crate) updated_at: String,
    pub(crate) completed_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TodoDocumentRecord {
    pub(crate) id: String,
    pub(crate) todo_id: String,
    pub(crate) project_id: String,
    pub(crate) relative_path: String,
    pub(crate) created_at: String,
}

pub(crate) struct TodosRepository<'a> {
    database: &'a AppDatabase,
}

impl<'a> TodosRepository<'a> {
    pub(crate) fn new(database: &'a AppDatabase) -> Self {
        Self { database }
    }

    /// `None` lists only standalone todos (`project_id IS NULL`).
    pub(crate) fn list(&self, project_id: Option<&str>) -> Result<Vec<TodoRecord>, AppError> {
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {TODO_COLUMNS} FROM todos WHERE {scope} \
             ORDER BY CASE WHEN due_at IS NULL THEN 1 ELSE 0 END, due_at, created_at, id",
            scope = if project_id.is_some() {
                "project_id = ?1"
            } else {
                "project_id IS NULL"
            }
        ))?;
        let mut todos = Vec::new();
        if let Some(project_id) = project_id {
            let rows = statement.query_map(params![project_id], todo_from_row)?;
            for todo in rows {
                todos.push(todo?);
            }
        } else {
            let rows = statement.query_map([], todo_from_row)?;
            for todo in rows {
                todos.push(todo?);
            }
        }
        Ok(todos)
    }

    /// Global open todos with a known due date on or before the supplied
    /// canonical calendar date. Project archive filtering is applied by the
    /// caller against the canonical project list.
    pub(crate) fn list_open_due_on_or_before(
        &self,
        cutoff_date: &str,
    ) -> Result<Vec<TodoRecord>, AppError> {
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {TODO_COLUMNS} FROM todos \
             WHERE status IN ('todo', 'in_progress') AND due_at IS NOT NULL AND due_at <= ?1 \
             ORDER BY due_at, created_at, id"
        ))?;
        let rows = statement.query_map(params![cutoff_date], todo_from_row)?;
        let mut todos = Vec::new();
        for todo in rows {
            todos.push(todo?);
        }
        Ok(todos)
    }

    pub(crate) fn get(&self, todo_id: &str) -> Result<Option<TodoRecord>, AppError> {
        validate_todo_id(todo_id)?;
        let connection = self.database.lock()?;
        Ok(connection
            .query_row(
                &format!("SELECT {TODO_COLUMNS} FROM todos WHERE id = ?1"),
                params![todo_id],
                todo_from_row,
            )
            .optional()?)
    }

    pub(crate) fn insert(&self, todo: &TodoRecord) -> Result<(), AppError> {
        validate_todo_id(&todo.id)?;
        let connection = self.database.lock()?;
        connection.execute(
            "INSERT INTO todos (\
                id, project_id, title, description, status, due_at, created_at, updated_at, \
                completed_at\
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                todo.id,
                todo.project_id,
                todo.title,
                todo.description,
                todo.status,
                todo.due_at,
                todo.created_at,
                todo.updated_at,
                todo.completed_at,
            ],
        )?;
        Ok(())
    }

    pub(crate) fn update_details(
        &self,
        todo_id: &str,
        title: &str,
        description: &str,
        due_at: Option<&str>,
        timestamp: &str,
    ) -> Result<bool, AppError> {
        validate_todo_id(todo_id)?;
        let connection = self.database.lock()?;
        let affected = connection.execute(
            "UPDATE todos SET title = ?2, description = ?3, due_at = ?4, updated_at = ?5 \
             WHERE id = ?1",
            params![todo_id, title, description, due_at, timestamp],
        )?;
        Ok(affected == 1)
    }

    pub(crate) fn update_status(
        &self,
        todo_id: &str,
        status: &str,
        completed_at: Option<&str>,
        timestamp: &str,
    ) -> Result<bool, AppError> {
        validate_todo_id(todo_id)?;
        let connection = self.database.lock()?;
        let affected = connection.execute(
            "UPDATE todos SET status = ?2, completed_at = ?3, updated_at = ?4 WHERE id = ?1",
            params![todo_id, status, completed_at, timestamp],
        )?;
        Ok(affected == 1)
    }

    pub(crate) fn links(&self, todo_id: &str) -> Result<Vec<TodoDocumentRecord>, AppError> {
        validate_todo_id(todo_id)?;
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, todo_id, project_id, relative_path, created_at FROM todo_docs \
             WHERE todo_id = ?1 ORDER BY created_at, id",
        )?;
        let rows = statement.query_map(params![todo_id], todo_document_from_row)?;
        let mut links = Vec::new();
        for link in rows {
            links.push(link?);
        }
        Ok(links)
    }

    /// Returns `false` when the same link already exists; duplicates never create a second row.
    pub(crate) fn insert_link(&self, link: &TodoDocumentRecord) -> Result<bool, AppError> {
        validate_todo_id(&link.id)?;
        validate_todo_id(&link.todo_id)?;
        let connection = self.database.lock()?;
        let affected = connection.execute(
            "INSERT INTO todo_docs (id, todo_id, project_id, relative_path, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5) \
             ON CONFLICT(todo_id, project_id, relative_path) DO NOTHING",
            params![
                link.id,
                link.todo_id,
                link.project_id,
                link.relative_path,
                link.created_at,
            ],
        )?;
        Ok(affected == 1)
    }

    pub(crate) fn delete_link(&self, todo_id: &str, link_id: &str) -> Result<bool, AppError> {
        validate_todo_id(todo_id)?;
        validate_todo_id(link_id)?;
        let connection = self.database.lock()?;
        let affected = connection.execute(
            "DELETE FROM todo_docs WHERE todo_id = ?1 AND id = ?2",
            params![todo_id, link_id],
        )?;
        Ok(affected == 1)
    }
}

const TODO_COLUMNS: &str = "id, project_id, title, description, status, due_at, created_at, \
    updated_at, completed_at";

fn todo_from_row(row: &Row<'_>) -> rusqlite::Result<TodoRecord> {
    Ok(TodoRecord {
        id: row.get(0)?,
        project_id: row.get(1)?,
        title: row.get(2)?,
        description: row.get(3)?,
        status: row.get(4)?,
        due_at: row.get(5)?,
        created_at: row.get(6)?,
        updated_at: row.get(7)?,
        completed_at: row.get(8)?,
    })
}

fn todo_document_from_row(row: &Row<'_>) -> rusqlite::Result<TodoDocumentRecord> {
    Ok(TodoDocumentRecord {
        id: row.get(0)?,
        todo_id: row.get(1)?,
        project_id: row.get(2)?,
        relative_path: row.get(3)?,
        created_at: row.get(4)?,
    })
}

fn validate_todo_id(todo_id: &str) -> Result<(), AppError> {
    let parsed = Uuid::parse_str(todo_id)
        .map_err(|_| AppError::new(AppErrorCode::InvalidTodo, "invalid todo ID"))?;
    if parsed.to_string() != todo_id {
        return Err(AppError::new(AppErrorCode::InvalidTodo, "invalid todo ID"));
    }
    Ok(())
}
