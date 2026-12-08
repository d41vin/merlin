use serde::Deserialize;
use tauri::State;

use crate::commands::settings::ContentFreeString;
use crate::db::AppDatabase;
use crate::error::AppError;
use crate::services::launch_actions::{
    LaunchActionInput, LaunchActionService, LaunchActionSummary, LaunchArgument,
    LaunchExecutionResult,
};
use crate::services::projects::ProjectService;

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LaunchArgumentArgs {
    Literal { value: ContentFreeString },
    RepositoryPath,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchActionInputArgs {
    name: ContentFreeString,
    action_kind: ContentFreeString,
    executable_path: Option<ContentFreeString>,
    #[serde(default)]
    arguments: Vec<LaunchArgumentArgs>,
    working_directory: Option<ContentFreeString>,
    url: Option<ContentFreeString>,
    folder_path: Option<ContentFreeString>,
}

impl LaunchActionInputArgs {
    fn into_input(self) -> LaunchActionInput {
        LaunchActionInput {
            name: self.name.0,
            action_kind: self.action_kind.0,
            executable_path: self.executable_path.map(|value| value.0),
            arguments: self
                .arguments
                .into_iter()
                .map(|argument| match argument {
                    LaunchArgumentArgs::Literal { value } => {
                        LaunchArgument::Literal { value: value.0 }
                    }
                    LaunchArgumentArgs::RepositoryPath => LaunchArgument::RepositoryPath,
                })
                .collect(),
            working_directory: self.working_directory.map(|value| value.0),
            url: self.url.map(|value| value.0),
            folder_path: self.folder_path.map(|value| value.0),
        }
    }
}

pub fn list_launch_actions(
    database: &AppDatabase,
    project_id: &str,
) -> Result<Vec<LaunchActionSummary>, AppError> {
    LaunchActionService::new(database).list(project_id)
}

pub fn create_launch_action(
    database: &AppDatabase,
    project_id: &str,
    input: &LaunchActionInput,
) -> Result<LaunchActionSummary, AppError> {
    LaunchActionService::new(database).create(project_id, input)
}

pub fn update_launch_action(
    database: &AppDatabase,
    action_id: &str,
    input: &LaunchActionInput,
) -> Result<LaunchActionSummary, AppError> {
    LaunchActionService::new(database).update(action_id, input)
}

pub fn delete_launch_action(database: &AppDatabase, action_id: &str) -> Result<(), AppError> {
    LaunchActionService::new(database).delete(action_id)
}

pub fn execute_launch_action(
    database: &AppDatabase,
    action_id: &str,
) -> Result<LaunchExecutionResult, AppError> {
    LaunchActionService::new(database).execute(action_id)
}

pub fn list_resource_launch_actions(
    database: &AppDatabase,
    resource_id: &str,
) -> Result<Vec<LaunchActionSummary>, AppError> {
    LaunchActionService::new(database).list_for_resource(resource_id)
}

pub fn create_resource_launch_action(
    database: &AppDatabase,
    resource_id: &str,
    input: &LaunchActionInput,
) -> Result<LaunchActionSummary, AppError> {
    LaunchActionService::new(database).create_for_resource(resource_id, input)
}

pub fn set_resource_launch_action_enabled(
    database: &AppDatabase,
    action_id: &str,
    enabled: bool,
) -> Result<LaunchActionSummary, AppError> {
    LaunchActionService::new(database).set_enabled(action_id, enabled)
}

pub fn open_chatgpt_project_url(database: &AppDatabase, project_id: &str) -> Result<(), AppError> {
    ProjectService::new(database).open_chatgpt_url(project_id)
}

#[tauri::command]
pub fn launch_actions_list(
    project_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<Vec<LaunchActionSummary>, AppError> {
    list_launch_actions(database.inner(), &project_id.0)
}

#[tauri::command]
pub fn launch_action_create(
    project_id: ContentFreeString,
    input: LaunchActionInputArgs,
    database: State<'_, AppDatabase>,
) -> Result<LaunchActionSummary, AppError> {
    create_launch_action(database.inner(), &project_id.0, &input.into_input())
}

#[tauri::command]
pub fn launch_action_update(
    action_id: ContentFreeString,
    input: LaunchActionInputArgs,
    database: State<'_, AppDatabase>,
) -> Result<LaunchActionSummary, AppError> {
    update_launch_action(database.inner(), &action_id.0, &input.into_input())
}

#[tauri::command]
pub fn launch_action_delete(
    action_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<(), AppError> {
    delete_launch_action(database.inner(), &action_id.0)
}

#[tauri::command]
pub fn launch_action_execute(
    action_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<LaunchExecutionResult, AppError> {
    execute_launch_action(database.inner(), &action_id.0)
}

#[tauri::command]
pub fn resource_launch_actions_list(
    resource_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<Vec<LaunchActionSummary>, AppError> {
    list_resource_launch_actions(database.inner(), &resource_id.0)
}

#[tauri::command]
pub fn resource_launch_action_create(
    resource_id: ContentFreeString,
    input: LaunchActionInputArgs,
    database: State<'_, AppDatabase>,
) -> Result<LaunchActionSummary, AppError> {
    create_resource_launch_action(database.inner(), &resource_id.0, &input.into_input())
}

#[tauri::command]
pub fn resource_launch_action_update(
    action_id: ContentFreeString,
    input: LaunchActionInputArgs,
    database: State<'_, AppDatabase>,
) -> Result<LaunchActionSummary, AppError> {
    update_launch_action(database.inner(), &action_id.0, &input.into_input())
}

#[tauri::command]
pub fn resource_launch_action_enabled(
    action_id: ContentFreeString,
    enabled: bool,
    database: State<'_, AppDatabase>,
) -> Result<LaunchActionSummary, AppError> {
    set_resource_launch_action_enabled(database.inner(), &action_id.0, enabled)
}

#[tauri::command]
pub fn resource_launch_action_delete(
    action_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<(), AppError> {
    delete_launch_action(database.inner(), &action_id.0)
}

#[tauri::command]
pub fn resource_launch_action_execute(
    action_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<LaunchExecutionResult, AppError> {
    execute_launch_action(database.inner(), &action_id.0)
}

#[tauri::command]
pub fn project_open_chatgpt_url(
    project_id: ContentFreeString,
    database: State<'_, AppDatabase>,
) -> Result<(), AppError> {
    open_chatgpt_project_url(database.inner(), &project_id.0)
}
