use std::path::Path;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::db::launch_actions::{LaunchActionRecord, LaunchActionsRepository};
use crate::db::projects::{ProjectRecord, ProjectsRepository};
use crate::db::resources::{ResourceRecord, ResourcesRepository};
use crate::db::{utc_timestamp, AppDatabase};
use crate::error::{AppError, AppErrorCode};
use crate::security::secret_detection::detect_secrets;
use crate::services::launch::{
    canonical_directory, canonical_executable, validate_argument_values, ProcessSpawner,
    SystemLaunchBackend, SystemOpener, ValidatedHttpsUrl, ValidatedLaunch,
};
use crate::services::projects::ProjectStatus;
use crate::services::resources::OwnershipStatus;

const MAX_NAME_LENGTH: usize = 120;
const MAX_ARGUMENT_COUNT: usize = 64;
const MAX_ARGUMENT_LENGTH: usize = 4_096;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LaunchActionKind {
    Application,
    Terminal,
    Url,
    Folder,
}

impl LaunchActionKind {
    pub(crate) fn parse(value: &str) -> Option<Self> {
        match value {
            "application" => Some(Self::Application),
            "terminal" => Some(Self::Terminal),
            "url" => Some(Self::Url),
            "folder" => Some(Self::Folder),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Application => "application",
            Self::Terminal => "terminal",
            Self::Url => "url",
            Self::Folder => "folder",
        }
    }
}

/// The launch-action owner is explicit and typed. Resource actions never carry a
/// project repository context, so the repository-path token is denied for them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LaunchActionOwnerType {
    Project,
    Resource,
}

impl LaunchActionOwnerType {
    pub(crate) fn parse(value: &str) -> Option<Self> {
        match value {
            "project" => Some(Self::Project),
            "resource" => Some(Self::Resource),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Project => "project",
            Self::Resource => "resource",
        }
    }
}

/// A typed argument. It is either a literal string or an explicit repository-path token.
/// There is no placeholder interpolation: a literal that looks like a token stays literal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LaunchArgument {
    Literal { value: String },
    RepositoryPath,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchActionSummary {
    pub id: String,
    pub owner_type: LaunchActionOwnerType,
    pub owner_id: String,
    pub name: String,
    pub action_kind: LaunchActionKind,
    pub enabled: bool,
    pub executable_path: Option<String>,
    pub arguments: Vec<LaunchArgument>,
    pub working_directory: Option<String>,
    pub url: Option<String>,
    pub folder_path: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchActionInput {
    pub name: String,
    pub action_kind: String,
    pub executable_path: Option<String>,
    pub arguments: Vec<LaunchArgument>,
    pub working_directory: Option<String>,
    pub url: Option<String>,
    pub folder_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchExecutionResult {
    pub action_id: String,
    pub action_kind: LaunchActionKind,
}

#[derive(Debug)]
struct ValidatedLaunchActionConfig {
    name: String,
    action_kind: LaunchActionKind,
    executable_path: Option<String>,
    arguments_json: String,
    working_directory: Option<String>,
    url: Option<String>,
    folder_path: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OwnerKind {
    Project,
    Resource,
}

impl OwnerKind {
    fn owner_type(self) -> LaunchActionOwnerType {
        match self {
            Self::Project => LaunchActionOwnerType::Project,
            Self::Resource => LaunchActionOwnerType::Resource,
        }
    }

    fn as_str(self) -> &'static str {
        self.owner_type().as_str()
    }
}

enum OwnerContext {
    Project(ProjectRecord),
    Resource(ResourceRecord),
}

impl OwnerContext {
    fn kind(&self) -> OwnerKind {
        match self {
            Self::Project(_) => OwnerKind::Project,
            Self::Resource(_) => OwnerKind::Resource,
        }
    }

    fn id(&self) -> &str {
        match self {
            Self::Project(project) => &project.id,
            Self::Resource(resource) => &resource.id,
        }
    }
}

pub struct LaunchActionService<'a> {
    actions: LaunchActionsRepository<'a>,
    projects: ProjectsRepository<'a>,
    resources: ResourcesRepository<'a>,
}

impl<'a> LaunchActionService<'a> {
    pub fn new(database: &'a AppDatabase) -> Self {
        Self {
            actions: LaunchActionsRepository::new(database),
            projects: ProjectsRepository::new(database),
            resources: ResourcesRepository::new(database),
        }
    }

    pub fn list(&self, project_id: &str) -> Result<Vec<LaunchActionSummary>, AppError> {
        let project = self.project(project_id)?;
        self.list_for(OwnerKind::Project, &project.id)
    }

    pub fn list_for_resource(
        &self,
        resource_id: &str,
    ) -> Result<Vec<LaunchActionSummary>, AppError> {
        let resource = self.resource(resource_id)?;
        self.list_for(OwnerKind::Resource, &resource.id)
    }

    pub fn create(
        &self,
        project_id: &str,
        input: &LaunchActionInput,
    ) -> Result<LaunchActionSummary, AppError> {
        let project = self.project(project_id)?;
        self.ensure_project_mutable(&project)?;
        self.create_for(OwnerKind::Project, &project.id, input)
    }

    pub fn create_for_resource(
        &self,
        resource_id: &str,
        input: &LaunchActionInput,
    ) -> Result<LaunchActionSummary, AppError> {
        let resource = self.resource(resource_id)?;
        self.ensure_resource_mutable(&resource)?;
        self.create_for(OwnerKind::Resource, &resource.id, input)
    }

    pub fn update(
        &self,
        action_id: &str,
        input: &LaunchActionInput,
    ) -> Result<LaunchActionSummary, AppError> {
        let action = self.action(action_id)?;
        let owner = self.mutable_owner(&action)?;
        let config = validate_input(owner.kind(), input)?;
        let timestamp = utc_timestamp()?;
        let record = LaunchActionRecord {
            id: action.id.clone(),
            owner_type: owner.kind().as_str().to_owned(),
            owner_id: owner.id().to_owned(),
            name: config.name,
            action_kind: config.action_kind.as_str().to_owned(),
            enabled: action.enabled,
            executable_path: config.executable_path,
            arguments_json: config.arguments_json,
            working_directory: config.working_directory,
            url: config.url,
            folder_path: config.folder_path,
            created_at: action.created_at.clone(),
            updated_at: timestamp,
        };
        if !self.actions.update(&action.id, &record)? {
            return Err(invalid_launch("launch action could not be updated"));
        }
        self.summary(&action.id)
    }

    pub fn set_enabled(
        &self,
        action_id: &str,
        enabled: bool,
    ) -> Result<LaunchActionSummary, AppError> {
        let action = self.action(action_id)?;
        self.mutable_owner(&action)?;
        let timestamp = utc_timestamp()?;
        if !self.actions.set_enabled(&action.id, enabled, &timestamp)? {
            return Err(invalid_launch("launch action could not be updated"));
        }
        self.summary(&action.id)
    }

    pub fn delete(&self, action_id: &str) -> Result<(), AppError> {
        let action = self.action(action_id)?;
        self.mutable_owner(&action)?;
        if !self.actions.delete(&action.id)? {
            return Err(invalid_launch("launch action could not be deleted"));
        }
        Ok(())
    }

    /// Production execution path. It never opens anything on a non-Windows platform.
    pub fn execute(&self, action_id: &str) -> Result<LaunchExecutionResult, AppError> {
        let backend = SystemLaunchBackend;
        self.execute_with(action_id, &backend, &backend)
    }

    /// Testable execution path. The caller supplies the opener and process spawner so no real
    /// browser, file manager, or console is opened during automated verification.
    pub fn execute_with(
        &self,
        action_id: &str,
        opener: &dyn SystemOpener,
        spawner: &dyn ProcessSpawner,
    ) -> Result<LaunchExecutionResult, AppError> {
        let action = self.action(action_id)?;
        let owner = self.mutable_owner(&action)?;
        if !action.enabled {
            return Err(launch_unavailable("this launch action is disabled"));
        }
        let kind = LaunchActionKind::parse(&action.action_kind)
            .ok_or_else(invalid_stored_configuration)?;
        let arguments = parse_arguments(&action.arguments_json)?;
        if owner.kind() == OwnerKind::Resource
            && arguments
                .iter()
                .any(|argument| matches!(argument, LaunchArgument::RepositoryPath))
        {
            return Err(invalid_stored_configuration());
        }

        match kind {
            LaunchActionKind::Url => {
                let url = action
                    .url
                    .as_deref()
                    .ok_or_else(invalid_stored_configuration)?;
                ensure_exclusive_fields(&action, kind, &arguments)?;
                let url =
                    ValidatedHttpsUrl::parse(url).map_err(|_| invalid_stored_configuration())?;
                opener.open_url(url.as_str())?;
            }
            LaunchActionKind::Folder => {
                let folder = action
                    .folder_path
                    .as_deref()
                    .ok_or_else(invalid_stored_configuration)?;
                ensure_exclusive_fields(&action, kind, &arguments)?;
                let folder = canonical_directory(Path::new(folder), "folder")
                    .map_err(|_| launch_unavailable("the configured folder is unavailable"))?;
                opener.open_folder(&folder)?;
            }
            LaunchActionKind::Application | LaunchActionKind::Terminal => {
                let executable_path = action
                    .executable_path
                    .as_deref()
                    .ok_or_else(invalid_stored_configuration)?;
                ensure_exclusive_fields(&action, kind, &arguments)?;
                let executable = std::fs::canonicalize(Path::new(executable_path))
                    .map_err(|_| launch_unavailable("the configured executable is unavailable"))?;
                let executable = canonical_executable(&executable)
                    .map_err(|_| invalid_stored_configuration())?;
                let working_directory = match action.working_directory.as_deref() {
                    Some(path) => std::fs::canonicalize(path).map_err(|_| {
                        launch_unavailable("the configured working directory is unavailable")
                    })?,
                    None => executable
                        .parent()
                        .ok_or_else(invalid_stored_configuration)?
                        .to_path_buf(),
                };
                let working_directory =
                    canonical_directory(&working_directory, "working directory")
                        .map_err(|_| invalid_stored_configuration())?;
                let resolved = self.resolve_arguments(&owner, &arguments)?;
                validate_argument_values(&resolved)?;
                let launch = ValidatedLaunch::new(&executable, &working_directory, resolved)?;
                match kind {
                    LaunchActionKind::Application => spawner.spawn_application(&launch)?,
                    LaunchActionKind::Terminal => spawner.spawn_terminal(&launch)?,
                    _ => unreachable!(),
                }
            }
        }

        Ok(LaunchExecutionResult {
            action_id: action.id,
            action_kind: kind,
        })
    }

    fn list_for(
        &self,
        owner_kind: OwnerKind,
        owner_id: &str,
    ) -> Result<Vec<LaunchActionSummary>, AppError> {
        self.actions
            .list(owner_kind.as_str(), owner_id)?
            .iter()
            .map(LaunchActionSummary::from_record)
            .collect()
    }

    fn create_for(
        &self,
        owner_kind: OwnerKind,
        owner_id: &str,
        input: &LaunchActionInput,
    ) -> Result<LaunchActionSummary, AppError> {
        let config = validate_input(owner_kind, input)?;
        let timestamp = utc_timestamp()?;
        let record = LaunchActionRecord {
            id: Uuid::new_v4().to_string(),
            owner_type: owner_kind.as_str().to_owned(),
            owner_id: owner_id.to_owned(),
            name: config.name,
            action_kind: config.action_kind.as_str().to_owned(),
            enabled: true,
            executable_path: config.executable_path,
            arguments_json: config.arguments_json,
            working_directory: config.working_directory,
            url: config.url,
            folder_path: config.folder_path,
            created_at: timestamp.clone(),
            updated_at: timestamp,
        };
        self.actions.insert(&record)?;
        self.summary(&record.id)
    }

    fn resolve_arguments(
        &self,
        owner: &OwnerContext,
        arguments: &[LaunchArgument],
    ) -> Result<Vec<String>, AppError> {
        validate_arguments(arguments)?;
        match owner {
            OwnerContext::Project(project) => {
                let repository_path = if arguments
                    .iter()
                    .any(|argument| matches!(argument, LaunchArgument::RepositoryPath))
                {
                    Some(self.repository_path(&project.id)?)
                } else {
                    None
                };
                arguments
                    .iter()
                    .map(|argument| match argument {
                        LaunchArgument::Literal { value } => Ok(value.clone()),
                        LaunchArgument::RepositoryPath => {
                            repository_path.clone().ok_or_else(|| {
                                launch_unavailable("the project repository is unavailable")
                            })
                        }
                    })
                    .collect()
            }
            OwnerContext::Resource(_) => {
                if arguments
                    .iter()
                    .any(|argument| matches!(argument, LaunchArgument::RepositoryPath))
                {
                    return Err(invalid_stored_configuration());
                }
                Ok(arguments
                    .iter()
                    .map(|argument| match argument {
                        LaunchArgument::Literal { value } => value.clone(),
                        LaunchArgument::RepositoryPath => unreachable!(),
                    })
                    .collect())
            }
        }
    }

    fn repository_path(&self, project_id: &str) -> Result<String, AppError> {
        let connection = self
            .projects
            .get_connection(project_id)?
            .ok_or_else(|| launch_unavailable("the project has no repository for this action"))?;
        let canonical = std::fs::canonicalize(Path::new(&connection.canonical_local_path))
            .map_err(|_| launch_unavailable("the project repository is unavailable"))?;
        if !canonical.is_dir() {
            return Err(launch_unavailable("the project repository is unavailable"));
        }
        canonical
            .to_str()
            .map(str::to_owned)
            .ok_or_else(|| launch_unavailable("the project repository path is unavailable"))
    }

    fn summary(&self, action_id: &str) -> Result<LaunchActionSummary, AppError> {
        LaunchActionSummary::from_record(&self.action(action_id)?)
    }

    fn action(&self, action_id: &str) -> Result<LaunchActionRecord, AppError> {
        self.actions
            .get(action_id)?
            .ok_or_else(|| invalid_launch("launch action does not exist"))
    }

    fn mutable_owner(&self, action: &LaunchActionRecord) -> Result<OwnerContext, AppError> {
        match LaunchActionOwnerType::parse(&action.owner_type)
            .ok_or_else(invalid_stored_configuration)?
        {
            LaunchActionOwnerType::Project => {
                let project = self.project(&action.owner_id)?;
                self.ensure_project_mutable(&project)?;
                Ok(OwnerContext::Project(project))
            }
            LaunchActionOwnerType::Resource => {
                let resource = self.resource(&action.owner_id)?;
                self.ensure_resource_mutable(&resource)?;
                Ok(OwnerContext::Resource(resource))
            }
        }
    }

    fn project(&self, project_id: &str) -> Result<ProjectRecord, AppError> {
        self.projects
            .get(project_id)?
            .ok_or_else(|| AppError::new(AppErrorCode::InvalidProject, "project does not exist"))
    }

    fn resource(&self, resource_id: &str) -> Result<ResourceRecord, AppError> {
        self.resources
            .get(resource_id)?
            .ok_or_else(|| invalid_launch("resource does not exist"))
    }

    fn ensure_project_mutable(&self, project: &ProjectRecord) -> Result<(), AppError> {
        match ProjectStatus::parse(&project.status) {
            Some(ProjectStatus::Archived) => Err(invalid_launch(
                "archived projects are read-only until they are restored",
            )),
            Some(_) => Ok(()),
            None => Err(AppError::database()),
        }
    }

    fn ensure_resource_mutable(&self, resource: &ResourceRecord) -> Result<(), AppError> {
        match OwnershipStatus::parse(&resource.ownership_status) {
            Some(OwnershipStatus::Archived) => Err(invalid_launch(
                "archived resources are read-only until they are restored",
            )),
            Some(_) => Ok(()),
            None => Err(AppError::database()),
        }
    }
}

impl LaunchActionSummary {
    pub(crate) fn from_record(record: &LaunchActionRecord) -> Result<Self, AppError> {
        let action_kind = LaunchActionKind::parse(&record.action_kind)
            .ok_or_else(invalid_stored_configuration)?;
        let owner_type = LaunchActionOwnerType::parse(&record.owner_type)
            .ok_or_else(invalid_stored_configuration)?;
        let arguments = parse_arguments(&record.arguments_json)?;
        if owner_type == LaunchActionOwnerType::Resource
            && arguments
                .iter()
                .any(|argument| matches!(argument, LaunchArgument::RepositoryPath))
        {
            return Err(invalid_stored_configuration());
        }
        Ok(Self {
            id: record.id.clone(),
            owner_type,
            owner_id: record.owner_id.clone(),
            name: record.name.clone(),
            action_kind,
            enabled: record.enabled,
            executable_path: record.executable_path.clone(),
            arguments,
            working_directory: record.working_directory.clone(),
            url: record.url.clone(),
            folder_path: record.folder_path.clone(),
            created_at: record.created_at.clone(),
            updated_at: record.updated_at.clone(),
        })
    }
}

fn validate_input(
    owner_kind: OwnerKind,
    input: &LaunchActionInput,
) -> Result<ValidatedLaunchActionConfig, AppError> {
    let name = validate_name(&input.name)?;
    let action_kind = LaunchActionKind::parse(input.action_kind.trim())
        .ok_or_else(|| invalid_launch("launch action kind is invalid"))?;
    let executable_path = normalize_optional(input.executable_path.as_deref());
    let working_directory = normalize_optional(input.working_directory.as_deref());
    let url = normalize_optional(input.url.as_deref());
    let folder_path = normalize_optional(input.folder_path.as_deref());

    if owner_kind == OwnerKind::Resource
        && input
            .arguments
            .iter()
            .any(|argument| matches!(argument, LaunchArgument::RepositoryPath))
    {
        return Err(invalid_launch(
            "resource launch actions cannot use the project repository path token",
        ));
    }

    match action_kind {
        LaunchActionKind::Application | LaunchActionKind::Terminal => {
            if url.is_some() || folder_path.is_some() {
                return Err(invalid_launch(
                    "a typed executable action cannot include a URL or folder",
                ));
            }
            let executable_path =
                executable_path.ok_or_else(|| invalid_launch("an executable path is required"))?;
            reject_secret(&executable_path, "the executable path")?;
            let executable_path = canonical_executable(Path::new(&executable_path))?;
            let working_directory = match working_directory {
                Some(path) => {
                    reject_secret(&path, "the working directory")?;
                    Some(canonical_directory(Path::new(&path), "working directory")?)
                }
                None => None,
            };
            validate_arguments(&input.arguments)?;
            let arguments_json =
                serde_json::to_string(&input.arguments).map_err(|_| AppError::database())?;
            Ok(ValidatedLaunchActionConfig {
                name,
                action_kind,
                executable_path: Some(path_string(&executable_path)?),
                arguments_json,
                working_directory: working_directory.as_deref().map(path_string).transpose()?,
                url: None,
                folder_path: None,
            })
        }
        LaunchActionKind::Url => {
            if executable_path.is_some()
                || working_directory.is_some()
                || folder_path.is_some()
                || !input.arguments.is_empty()
            {
                return Err(invalid_launch(
                    "a URL action cannot include an executable, working directory, folder, or arguments",
                ));
            }
            let url = url.ok_or_else(|| invalid_launch("a URL is required"))?;
            reject_secret(&url, "the URL")?;
            let url = ValidatedHttpsUrl::parse(&url)?;
            Ok(ValidatedLaunchActionConfig {
                name,
                action_kind,
                executable_path: None,
                arguments_json: "[]".to_owned(),
                working_directory: None,
                url: Some(url.as_str().to_owned()),
                folder_path: None,
            })
        }
        LaunchActionKind::Folder => {
            if executable_path.is_some()
                || working_directory.is_some()
                || url.is_some()
                || !input.arguments.is_empty()
            {
                return Err(invalid_launch(
                    "a folder action cannot include an executable, working directory, URL, or arguments",
                ));
            }
            let folder_path = folder_path.ok_or_else(|| invalid_launch("a folder is required"))?;
            reject_secret(&folder_path, "the folder path")?;
            let folder_path = canonical_directory(Path::new(&folder_path), "folder")?;
            Ok(ValidatedLaunchActionConfig {
                name,
                action_kind,
                executable_path: None,
                arguments_json: "[]".to_owned(),
                working_directory: None,
                url: None,
                folder_path: Some(path_string(&folder_path)?),
            })
        }
    }
}

fn validate_name(value: &str) -> Result<String, AppError> {
    let value = value.trim();
    if value.is_empty() || value.len() > MAX_NAME_LENGTH || value.chars().any(char::is_control) {
        return Err(invalid_launch("launch action name is invalid"));
    }
    reject_secret(value, "the launch action name")?;
    Ok(value.to_owned())
}

fn reject_secret(value: &str, role: &str) -> Result<(), AppError> {
    if !detect_secrets(value.as_bytes()).is_empty() {
        return Err(invalid_launch(format!(
            "{role} cannot contain values that look like secrets"
        )));
    }
    Ok(())
}

fn validate_arguments(arguments: &[LaunchArgument]) -> Result<(), AppError> {
    if arguments.len() > MAX_ARGUMENT_COUNT {
        return Err(invalid_launch("too many arguments"));
    }
    for argument in arguments {
        if let LaunchArgument::Literal { value } = argument {
            if value.is_empty()
                || value.len() > MAX_ARGUMENT_LENGTH
                || value.chars().any(char::is_control)
            {
                return Err(invalid_launch(
                    "arguments must be nonempty bounded strings without NUL or control characters",
                ));
            }
            if !detect_secrets(value.as_bytes()).is_empty() {
                return Err(invalid_launch(
                    "arguments cannot contain values that look like secrets",
                ));
            }
        }
    }
    Ok(())
}

fn parse_arguments(value: &str) -> Result<Vec<LaunchArgument>, AppError> {
    let arguments: Vec<LaunchArgument> =
        serde_json::from_str(value).map_err(|_| invalid_stored_configuration())?;
    validate_arguments(&arguments)?;
    Ok(arguments)
}

fn ensure_exclusive_fields(
    action: &LaunchActionRecord,
    kind: LaunchActionKind,
    arguments: &[LaunchArgument],
) -> Result<(), AppError> {
    match kind {
        LaunchActionKind::Application | LaunchActionKind::Terminal => {
            if action.url.is_some() || action.folder_path.is_some() {
                return Err(invalid_stored_configuration());
            }
        }
        LaunchActionKind::Url => {
            if action.executable_path.is_some()
                || action.working_directory.is_some()
                || action.folder_path.is_some()
                || !arguments.is_empty()
            {
                return Err(invalid_stored_configuration());
            }
        }
        LaunchActionKind::Folder => {
            if action.executable_path.is_some()
                || action.working_directory.is_some()
                || action.url.is_some()
                || !arguments.is_empty()
            {
                return Err(invalid_stored_configuration());
            }
        }
    }
    Ok(())
}

fn normalize_optional(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

fn path_string(path: &Path) -> Result<String, AppError> {
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| invalid_launch("launch action path is not valid Unicode"))
}

fn invalid_launch(message: impl Into<String>) -> AppError {
    AppError::new(AppErrorCode::InvalidLaunch, message)
}

fn invalid_stored_configuration() -> AppError {
    invalid_launch("stored launch action configuration is invalid")
}

fn launch_unavailable(message: impl Into<String>) -> AppError {
    AppError::new(AppErrorCode::LaunchUnavailable, message)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{LaunchActionInput, LaunchActionKind, LaunchArgument, OwnerKind};
    use crate::db::AppDatabase;
    use crate::error::AppErrorCode;
    use crate::services::launch::canonical_directory;
    use crate::services::projects::ProjectService;

    fn valid_executable(directory: &std::path::Path) -> std::path::PathBuf {
        let executable = directory.join("tool.exe");
        fs::write(&executable, b"fixture").expect("synthetic executable");
        executable
    }

    fn input(kind: &str) -> LaunchActionInput {
        LaunchActionInput {
            name: "Tool".to_owned(),
            action_kind: kind.to_owned(),
            executable_path: None,
            arguments: Vec::new(),
            working_directory: None,
            url: None,
            folder_path: None,
        }
    }

    #[test]
    fn every_kind_parses_and_unsafe_variants_are_rejected() {
        for (value, expected) in [
            ("application", LaunchActionKind::Application),
            ("terminal", LaunchActionKind::Terminal),
            ("url", LaunchActionKind::Url),
            ("folder", LaunchActionKind::Folder),
        ] {
            assert_eq!(LaunchActionKind::parse(value), Some(expected));
        }
        for invalid in ["", "shell", "command", "Application", "url "] {
            assert_eq!(LaunchActionKind::parse(invalid), None);
        }
    }

    #[test]
    fn per_kind_configuration_is_exclusive_and_canonicalized() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let executable = valid_executable(directory.path());
        let folder = directory.path().join("folder");
        fs::create_dir(&folder).expect("folder");

        let mut application = input("application");
        application.executable_path = Some(executable.to_string_lossy().into_owned());
        application.arguments = vec![LaunchArgument::Literal {
            value: "--mode=direct".to_owned(),
        }];
        application.working_directory = Some(folder.to_string_lossy().into_owned());
        assert!(super::validate_input(OwnerKind::Project, &application).is_ok());
        assert!(super::validate_input(OwnerKind::Resource, &application).is_ok());

        let mut with_url = application.clone();
        with_url.url = Some("https://example.com".to_owned());
        assert_eq!(
            super::validate_input(OwnerKind::Project, &with_url)
                .expect_err("mixed executable and URL")
                .code,
            AppErrorCode::InvalidLaunch
        );

        let mut folder_action = input("folder");
        folder_action.folder_path = Some(folder.to_string_lossy().into_owned());
        assert!(super::validate_input(OwnerKind::Project, &folder_action).is_ok());
        folder_action.arguments = vec![LaunchArgument::RepositoryPath];
        assert_eq!(
            super::validate_input(OwnerKind::Project, &folder_action)
                .expect_err("folder with arguments")
                .code,
            AppErrorCode::InvalidLaunch
        );

        let mut url_action = input("url");
        url_action.url = Some("http://example.com".to_owned());
        assert_eq!(
            super::validate_input(OwnerKind::Project, &url_action)
                .expect_err("non-HTTPS URL")
                .code,
            AppErrorCode::InvalidUrl
        );
        url_action.url = Some("https://example.com/g/merlin".to_owned());
        assert!(super::validate_input(OwnerKind::Project, &url_action).is_ok());
        assert!(super::validate_input(OwnerKind::Resource, &url_action).is_ok());
    }

    #[test]
    fn resource_actions_reject_the_repository_path_token() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let executable = valid_executable(directory.path());

        let mut application = input("application");
        application.executable_path = Some(executable.to_string_lossy().into_owned());
        application.arguments = vec![LaunchArgument::RepositoryPath];
        assert_eq!(
            super::validate_input(OwnerKind::Resource, &application)
                .expect_err("resource token")
                .code,
            AppErrorCode::InvalidLaunch
        );
        assert!(super::validate_input(OwnerKind::Project, &application).is_ok());

        let mut terminal = application.clone();
        terminal.action_kind = "terminal".to_owned();
        assert!(super::validate_input(OwnerKind::Resource, &terminal).is_err());
    }

    #[test]
    fn executable_working_directory_and_folder_validation_rejects_unsafe_shapes() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let executable = valid_executable(directory.path());
        let not_executable = directory.path().join("notes.txt");
        fs::write(&not_executable, b"no").expect("text fixture");

        let mut application = input("application");
        application.executable_path = Some(not_executable.to_string_lossy().into_owned());
        assert_eq!(
            super::validate_input(OwnerKind::Project, &application)
                .expect_err("non-exe")
                .code,
            AppErrorCode::InvalidLaunch
        );

        let denied = directory.path().join("cmd.exe");
        fs::write(&denied, b"fixture").expect("denied host fixture");
        application.executable_path = Some(denied.to_string_lossy().into_owned());
        assert_eq!(
            super::validate_input(OwnerKind::Project, &application)
                .expect_err("denied host")
                .code,
            AppErrorCode::InvalidLaunch
        );

        application.executable_path = Some(executable.to_string_lossy().into_owned());
        application.working_directory = Some(not_executable.to_string_lossy().into_owned());
        assert_eq!(
            super::validate_input(OwnerKind::Project, &application)
                .expect_err("working directory is a file")
                .code,
            AppErrorCode::InvalidLaunch
        );

        let mut folder = input("folder");
        folder.folder_path = Some(
            directory
                .path()
                .join("missing")
                .to_string_lossy()
                .into_owned(),
        );
        assert_eq!(
            super::validate_input(OwnerKind::Project, &folder)
                .expect_err("missing folder")
                .code,
            AppErrorCode::InvalidLaunch
        );
        folder.folder_path = Some(not_executable.to_string_lossy().into_owned());
        assert_eq!(
            super::validate_input(OwnerKind::Project, &folder)
                .expect_err("folder is a file")
                .code,
            AppErrorCode::InvalidLaunch
        );
        assert_eq!(
            canonical_directory(&directory.path().join("missing"), "folder")
                .expect_err("missing directory")
                .code,
            AppErrorCode::InvalidLaunch
        );
    }

    #[test]
    fn arguments_are_bounded_control_free_secret_free_and_tokens_stay_literal() {
        assert!(super::validate_arguments(&[LaunchArgument::Literal {
            value: "repository_path".to_owned()
        }])
        .is_ok());
        let too_many = vec![
            LaunchArgument::Literal {
                value: "x".to_owned()
            };
            65
        ];
        assert!(super::validate_arguments(&too_many).is_err());
        for invalid in [
            String::new(),
            "contains\0nul".to_owned(),
            "line\nbreak".to_owned(),
            "x".repeat(4_097),
            "sk-proj-abcdefghijklmnopqrstuvwxyz012345".to_owned(),
        ] {
            let error = super::validate_arguments(&[LaunchArgument::Literal { value: invalid }])
                .expect_err("unsafe literal accepted");
            assert_eq!(error.code, AppErrorCode::InvalidLaunch);
            assert!(!error.message.contains("sk-proj"));
            assert!(!error.message.contains("line"));
        }
    }

    #[test]
    fn labels_urls_and_directories_reject_secret_like_values_without_echoing_them() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let executable = valid_executable(directory.path());
        let secret = "sk-proj-abcdefghijklmnopqrstuvwxyz012345";

        let mut application = input("application");
        application.name = secret.to_owned();
        application.executable_path = Some(executable.to_string_lossy().into_owned());
        let error = super::validate_input(OwnerKind::Project, &application)
            .expect_err("secret label accepted");
        assert_eq!(error.code, AppErrorCode::InvalidLaunch);
        assert!(!error.message.contains(secret));

        let mut url = input("url");
        url.url = Some(format!("https://example.com/{secret}"));
        let error =
            super::validate_input(OwnerKind::Resource, &url).expect_err("secret URL accepted");
        assert_eq!(error.code, AppErrorCode::InvalidLaunch);
        assert!(!error.message.contains(secret));

        let mut folder = input("folder");
        folder.name = "Folder".to_owned();
        folder.folder_path = Some(directory.path().to_string_lossy().into_owned());
        assert!(super::validate_input(OwnerKind::Resource, &folder).is_ok());
    }

    #[test]
    fn archived_projects_reject_launch_action_mutation() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let database = AppDatabase::open_in_data_dir(directory.path()).expect("open database");
        let projects = ProjectService::new(&database);
        let project = projects
            .create_project("Archived project", "")
            .expect("create project");
        let mut archive_input = input("url");
        archive_input.url = Some("https://example.com".to_owned());
        let service = super::LaunchActionService::new(&database);
        service
            .create(&project.id, &archive_input)
            .expect("create before archive");
        projects
            .archive_project(&project.id, None)
            .expect("archive project");
        assert_eq!(
            service
                .create(&project.id, &archive_input)
                .expect_err("archived create")
                .code,
            AppErrorCode::InvalidLaunch
        );
        assert!(service.list(&project.id).is_ok(), "archived projects list");
    }
}
