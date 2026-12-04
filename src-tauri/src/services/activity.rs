use std::path::Path;

use serde::Serialize;
use serde_json::{json, Value};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};
use uuid::Uuid;

use crate::db::activity::{metadata_value, ActivityEventRecord, ActivityRepository};
use crate::db::projects::ProjectsRepository;
use crate::db::AppDatabase;
use crate::error::{AppError, AppErrorCode};
use crate::services::git_process::run_git;
use crate::services::projects::ProjectStatus;

pub const MAX_ACTIVITY_SUMMARY_LENGTH: usize = 500;
const MAX_GIT_SUBJECT_LENGTH: usize = 200;
const MAX_METADATA_BYTES: usize = 8_192;
const GIT_LOG_FORMAT: &str = "--format=%H%x1f%ct%x1f%s";
const GIT_LOG_ARGS: [&str; 7] = [
    "log",
    "--no-color",
    "--no-decorate",
    "--no-show-signature",
    "--max-count=200",
    GIT_LOG_FORMAT,
    "HEAD",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivitySource {
    Git,
    Merlin,
}

impl ActivitySource {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "git" => Some(Self::Git),
            "merlin" => Some(Self::Merlin),
            _ => None,
        }
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Git => "git",
            Self::Merlin => "merlin",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityEventType {
    GitCommit,
    TodoCompleted,
    MilestoneStatusChanged,
    DocumentChanged,
    ProjectArchived,
    ProjectRestored,
    ResourceAllocated,
}

impl ActivityEventType {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "git_commit" => Some(Self::GitCommit),
            "todo_completed" => Some(Self::TodoCompleted),
            "milestone_status_changed" => Some(Self::MilestoneStatusChanged),
            "document_changed" => Some(Self::DocumentChanged),
            "project_archived" => Some(Self::ProjectArchived),
            "project_restored" => Some(Self::ProjectRestored),
            "resource_allocated" => Some(Self::ResourceAllocated),
            _ => None,
        }
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::GitCommit => "git_commit",
            Self::TodoCompleted => "todo_completed",
            Self::MilestoneStatusChanged => "milestone_status_changed",
            Self::DocumentChanged => "document_changed",
            Self::ProjectArchived => "project_archived",
            Self::ProjectRestored => "project_restored",
            Self::ResourceAllocated => "resource_allocated",
        }
    }

    pub(crate) fn is_git(self) -> bool {
        matches!(self, Self::GitCommit)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityGitStatus {
    Available,
    Unavailable,
    NoRepository,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityRefreshResult {
    pub git_status: ActivityGitStatus,
    pub imported_count: usize,
    pub first_commit_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityEventSummary {
    pub id: String,
    pub project_id: String,
    pub source: ActivitySource,
    pub event_type: ActivityEventType,
    pub summary: String,
    pub occurred_at: String,
    pub external_id: Option<String>,
    pub created_at: String,
    pub metadata: Value,
}

pub struct ActivityService<'a> {
    projects: ProjectsRepository<'a>,
    activity: ActivityRepository<'a>,
}

impl<'a> ActivityService<'a> {
    pub fn new(database: &'a AppDatabase) -> Self {
        Self {
            projects: ProjectsRepository::new(database),
            activity: ActivityRepository::new(database),
        }
    }

    pub fn list(&self, project_id: &str) -> Result<Vec<ActivityEventSummary>, AppError> {
        let project = self.project(project_id)?;
        self.activity
            .list(&project.id)?
            .iter()
            .map(ActivityEventSummary::from_record)
            .collect()
    }

    /// Imports bounded Git commit events on an explicit project open or refresh. Never deletes
    /// previously imported events and never fabricates a commit that Git did not report.
    pub fn refresh(&self, project_id: &str) -> Result<ActivityRefreshResult, AppError> {
        let project = self.project(project_id)?;
        if ProjectStatus::parse(&project.status) == Some(ProjectStatus::Archived) {
            return Ok(unavailable_refresh());
        }
        let Some(connection) = self.projects.get_connection(&project.id)? else {
            return Ok(ActivityRefreshResult {
                git_status: ActivityGitStatus::NoRepository,
                imported_count: 0,
                first_commit_at: None,
            });
        };
        let repository = Path::new(&connection.canonical_local_path);
        if !repository.is_dir() {
            return Ok(unavailable_refresh());
        }
        let Some(log) = run_git(repository, &GIT_LOG_ARGS) else {
            return Ok(unavailable_refresh());
        };
        if !log.success {
            return Ok(unavailable_refresh());
        }
        let events = parse_git_log(&log.stdout, &project.id);
        let imported_count = self.activity.insert_git_batch(&events)?;
        Ok(ActivityRefreshResult {
            git_status: ActivityGitStatus::Available,
            imported_count,
            first_commit_at: read_first_commit_at(repository),
        })
    }

    pub(crate) fn insert_merlin_event(
        &self,
        project_id: &str,
        event_type: ActivityEventType,
        summary: &str,
        occurred_at: &str,
        metadata: Value,
    ) -> Result<(), AppError> {
        if event_type.is_git() {
            return Err(invalid_activity(
                "Git commit events require a commit identity",
            ));
        }
        let project = self.project(project_id)?;
        let record = ActivityEventRecord {
            id: Uuid::new_v4().to_string(),
            project_id: project.id,
            source: ActivitySource::Merlin.as_str().to_owned(),
            event_type: event_type.as_str().to_owned(),
            summary: normalize_summary(summary)?,
            occurred_at: normalize_timestamp(occurred_at)?,
            external_id: None,
            metadata_json: serialize_metadata(&metadata)?,
            created_at: normalize_timestamp(occurred_at)?,
        };
        self.activity.insert_merlin(&record)
    }

    fn project(&self, project_id: &str) -> Result<crate::db::projects::ProjectRecord, AppError> {
        validate_project_id(project_id)?;
        self.projects
            .get(project_id)?
            .ok_or_else(|| invalid_activity("project does not exist"))
    }
}

impl ActivityEventSummary {
    fn from_record(record: &ActivityEventRecord) -> Result<Self, AppError> {
        Ok(Self {
            id: record.id.clone(),
            project_id: record.project_id.clone(),
            source: ActivitySource::parse(&record.source).ok_or_else(AppError::database)?,
            event_type: ActivityEventType::parse(&record.event_type)
                .ok_or_else(AppError::database)?,
            summary: record.summary.clone(),
            occurred_at: record.occurred_at.clone(),
            external_id: record.external_id.clone(),
            created_at: record.created_at.clone(),
            metadata: metadata_value(&record.metadata_json),
        })
    }
}

/// Best-effort Merlin activity insertion. Callers invoke this only after their primary operation
/// succeeded; an activity failure never turns that success into a reported failure.
pub(crate) fn record_merlin_event_best_effort(
    database: &AppDatabase,
    project_id: &str,
    event_type: ActivityEventType,
    summary: &str,
    occurred_at: &str,
    metadata: Value,
) {
    let _ = ActivityService::new(database).insert_merlin_event(
        project_id,
        event_type,
        summary,
        occurred_at,
        metadata,
    );
}

pub(crate) fn document_changed_metadata(relative_path: &str, action: &str) -> Value {
    json!({ "path": relative_path, "action": action })
}

fn unavailable_refresh() -> ActivityRefreshResult {
    ActivityRefreshResult {
        git_status: ActivityGitStatus::Unavailable,
        imported_count: 0,
        first_commit_at: None,
    }
}

fn parse_git_log(stdout: &str, project_id: &str) -> Vec<ActivityEventRecord> {
    stdout
        .lines()
        .filter_map(|line| parse_git_log_line(line, project_id))
        .collect()
}

fn parse_git_log_line(line: &str, project_id: &str) -> Option<ActivityEventRecord> {
    let mut parts = line.splitn(3, '\u{1f}');
    let commit_id = parts.next()?.trim();
    let timestamp = parts.next()?.trim();
    let subject = parts.next()?;
    if !is_valid_commit_id(commit_id) {
        return None;
    }
    let occurred_at = format_commit_timestamp(timestamp)?;
    let summary = git_summary(commit_id, subject);
    Some(ActivityEventRecord {
        id: Uuid::new_v4().to_string(),
        project_id: project_id.to_owned(),
        source: ActivitySource::Git.as_str().to_owned(),
        event_type: ActivityEventType::GitCommit.as_str().to_owned(),
        summary,
        occurred_at: occurred_at.clone(),
        external_id: Some(commit_id.to_owned()),
        metadata_json: "{}".to_owned(),
        created_at: occurred_at,
    })
}

fn read_first_commit_at(repository: &Path) -> Option<String> {
    let shallow = run_git(repository, &["rev-parse", "--is-shallow-repository"])?;
    if !shallow.success || shallow.stdout.trim() != "false" {
        return None;
    }
    let roots = run_git(repository, &["rev-list", "--max-parents=0", "HEAD"])?;
    if !roots.success {
        return None;
    }
    let mut hashes = roots
        .stdout
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty());
    let root = hashes.next()?;
    if hashes.next().is_some() || !is_valid_commit_id(root) {
        return None;
    }
    let timestamp = run_git(repository, &["show", "-s", "--format=%ct", root])?;
    if !timestamp.success {
        return None;
    }
    format_commit_timestamp(timestamp.stdout.trim())
}

fn is_valid_commit_id(value: &str) -> bool {
    (value.len() == 40 || value.len() == 64) && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn format_commit_timestamp(value: &str) -> Option<String> {
    let seconds: i64 = value.trim().parse().ok()?;
    if seconds < 0 {
        return None;
    }
    OffsetDateTime::from_unix_timestamp(seconds)
        .ok()?
        .format(&Rfc3339)
        .ok()
}

fn git_summary(commit_id: &str, subject: &str) -> String {
    let subject = sanitize_git_subject(subject);
    if subject.is_empty() {
        format!("Commit {}", &commit_id[..7])
    } else {
        subject
    }
}

fn sanitize_git_subject(value: &str) -> String {
    let cleaned: String = value
        .chars()
        .map(|character| {
            if character.is_control() || character == '\u{1f}' {
                ' '
            } else {
                character
            }
        })
        .collect();
    let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    truncate_chars(&collapsed, MAX_GIT_SUBJECT_LENGTH)
}

fn normalize_summary(value: &str) -> Result<String, AppError> {
    let value = value.trim();
    if value.is_empty() || value.chars().any(char::is_control) {
        return Err(invalid_activity("activity summary is invalid"));
    }
    Ok(truncate_chars(value, MAX_ACTIVITY_SUMMARY_LENGTH))
}

fn normalize_timestamp(value: &str) -> Result<String, AppError> {
    let value = value.trim();
    if value.is_empty() || value.len() > 64 || value.chars().any(char::is_control) {
        return Err(invalid_activity("activity timestamp is invalid"));
    }
    OffsetDateTime::parse(value, &Rfc3339)
        .map_err(|_| invalid_activity("activity timestamp is invalid"))?;
    Ok(value.to_owned())
}

fn serialize_metadata(metadata: &Value) -> Result<String, AppError> {
    if !metadata.is_object() {
        return Err(invalid_activity(
            "activity metadata must be a structured object",
        ));
    }
    let serialized = serde_json::to_string(metadata)?;
    if serialized.len() > MAX_METADATA_BYTES || serialized.chars().any(char::is_control) {
        return Err(invalid_activity("activity metadata is invalid"));
    }
    Ok(serialized)
}

fn truncate_chars(value: &str, max_chars: usize) -> String {
    value.chars().take(max_chars).collect()
}

fn validate_project_id(project_id: &str) -> Result<(), AppError> {
    let parsed = Uuid::parse_str(project_id).map_err(|_| invalid_activity("invalid project ID"))?;
    if parsed.to_string() != project_id {
        return Err(invalid_activity("invalid project ID"));
    }
    Ok(())
}

fn invalid_activity(message: impl Into<String>) -> AppError {
    AppError::new(AppErrorCode::InvalidActivity, message)
}

#[cfg(test)]
mod tests {
    use super::{
        format_commit_timestamp, git_summary, is_valid_commit_id, normalize_summary,
        normalize_timestamp, parse_git_log_line, sanitize_git_subject, serialize_metadata,
        ActivityEventType, ActivitySource, MAX_ACTIVITY_SUMMARY_LENGTH, MAX_GIT_SUBJECT_LENGTH,
    };
    use serde_json::json;

    const HASH: &str = "0123456789abcdef0123456789abcdef01234567";

    #[test]
    fn event_sources_and_types_classify_git_and_merlin_events() {
        assert_eq!(ActivitySource::parse("git"), Some(ActivitySource::Git));
        assert_eq!(
            ActivitySource::parse("merlin"),
            Some(ActivitySource::Merlin)
        );
        assert_eq!(ActivitySource::parse("Git"), None);
        assert!(ActivityEventType::GitCommit.is_git());
        for event_type in [
            ActivityEventType::TodoCompleted,
            ActivityEventType::MilestoneStatusChanged,
            ActivityEventType::DocumentChanged,
            ActivityEventType::ProjectArchived,
            ActivityEventType::ProjectRestored,
            ActivityEventType::ResourceAllocated,
        ] {
            assert!(!event_type.is_git());
        }
    }

    #[test]
    fn git_subjects_are_sanitized_truncated_and_kept_inert() {
        assert_eq!(
            sanitize_git_subject("  fix:\tvalue\nnext  "),
            "fix: value next"
        );
        assert_eq!(
            sanitize_git_subject("fix: $(rm -rf) & echo `whoami` | cat > result"),
            "fix: $(rm -rf) & echo `whoami` | cat > result"
        );
        let truncated = sanitize_git_subject(&"x".repeat(300));
        assert_eq!(truncated.chars().count(), MAX_GIT_SUBJECT_LENGTH);
        assert_eq!(git_summary(HASH, "  "), "Commit 0123456");
        assert_eq!(git_summary(HASH, "  Ship it  "), "Ship it");
    }

    #[test]
    fn git_log_records_require_a_valid_hash_and_unix_timestamp() {
        let line = format!("{HASH}\u{1f}1700000000\u{1f}Ship it");
        let event = parse_git_log_line(&line, "11111111-1111-4111-8111-111111111111")
            .expect("valid record");
        assert_eq!(event.external_id.as_deref(), Some(HASH));
        assert_eq!(event.summary, "Ship it");
        assert_eq!(event.metadata_json, "{}");
        assert!(event.occurred_at.starts_with("2023-11-14"));

        assert!(parse_git_log_line(
            "abc\u{1f}1700000000\u{1f}bad hash",
            "11111111-1111-4111-8111-111111111111"
        )
        .is_none());
        assert!(parse_git_log_line(
            &format!("{HASH}\u{1f}not-a-timestamp\u{1f}bad time"),
            "11111111-1111-4111-8111-111111111111"
        )
        .is_none());
        assert!(
            parse_git_log_line("missing separators", "11111111-1111-4111-8111-111111111111")
                .is_none()
        );
        assert!(is_valid_commit_id(HASH));
        assert!(is_valid_commit_id(&"a".repeat(64)));
        assert!(!is_valid_commit_id(&"a".repeat(39)));
        assert!(!is_valid_commit_id(&format!("{}z", &HASH[..39])));
    }

    #[test]
    fn metadata_is_structured_and_summaries_are_bounded() {
        assert_eq!(
            format_commit_timestamp("0").as_deref(),
            Some("1970-01-01T00:00:00Z")
        );
        assert!(format_commit_timestamp("-1").is_none());
        assert!(format_commit_timestamp("999999999999999999").is_none());
        assert!(json!({ "todoId": HASH }).is_object());
        assert!(!json!(["not", "structured"]).is_object());

        assert_eq!(
            normalize_summary("  Completed todo: Ship it  ").expect("valid summary"),
            "Completed todo: Ship it"
        );
        assert!(normalize_summary("   ").is_err());
        assert!(normalize_summary("line\nbreak").is_err());
        let truncated = normalize_summary(&"s".repeat(600)).expect("bounded summary");
        assert_eq!(truncated.chars().count(), MAX_ACTIVITY_SUMMARY_LENGTH);

        assert_eq!(
            serialize_metadata(&json!({ "todoId": HASH })).expect("metadata"),
            format!("{{\"todoId\":\"{HASH}\"}}")
        );
        assert!(serialize_metadata(&json!(["array"])).is_err());
        assert!(serialize_metadata(&json!({ "value": "x".repeat(9_000) })).is_err());

        assert!(normalize_timestamp("2026-11-30T10:00:00Z").is_ok());
        assert!(normalize_timestamp("not-a-timestamp").is_err());
        assert!(normalize_timestamp("2026-11-30T10:00:00Z\n").is_ok());
    }
}
