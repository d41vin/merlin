use serde::Serialize;
use serde_json::json;
use uuid::Uuid;

use crate::db::milestones::{MilestoneRecord, MilestonesRepository};
use crate::db::projects::{ProjectRecord, ProjectsRepository};
use crate::db::{utc_timestamp, AppDatabase};
use crate::error::{AppError, AppErrorCode};
use crate::services::activity::{record_merlin_event_best_effort, ActivityEventType};
use crate::services::date::normalize_date_only;
use crate::services::projects::ProjectStatus;

const MAX_MILESTONE_TITLE_LENGTH: usize = 200;
const MAX_MILESTONE_DESCRIPTION_LENGTH: usize = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MilestoneStatus {
    Upcoming,
    Completed,
    Cancelled,
}

impl MilestoneStatus {
    pub(crate) fn parse(value: &str) -> Option<Self> {
        match value {
            "upcoming" => Some(Self::Upcoming),
            "completed" => Some(Self::Completed),
            "cancelled" => Some(Self::Cancelled),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Upcoming => "upcoming",
            Self::Completed => "completed",
            Self::Cancelled => "cancelled",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MilestoneSummary {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub description: String,
    pub target_date: Option<String>,
    pub status: MilestoneStatus,
    pub created_at: String,
    pub updated_at: String,
}

pub struct MilestoneService<'a> {
    database: &'a AppDatabase,
    milestones: MilestonesRepository<'a>,
    projects: ProjectsRepository<'a>,
}

impl<'a> MilestoneService<'a> {
    pub fn new(database: &'a AppDatabase) -> Self {
        Self {
            database,
            milestones: MilestonesRepository::new(database),
            projects: ProjectsRepository::new(database),
        }
    }

    pub fn list(&self, project_id: &str) -> Result<Vec<MilestoneSummary>, AppError> {
        let project = self.project(project_id)?;
        self.milestones
            .list(&project.id)?
            .iter()
            .map(MilestoneSummary::from_record)
            .collect()
    }

    pub fn create(
        &self,
        project_id: &str,
        title: &str,
        description: &str,
        target_date: Option<&str>,
    ) -> Result<MilestoneSummary, AppError> {
        let project = self.project(project_id)?;
        self.ensure_project_mutable(&project)?;
        let title = validate_title(title)?;
        let description = validate_description(description)?;
        let target_date = normalize_target_date(target_date)?;
        let timestamp = utc_timestamp()?;
        let milestone = MilestoneRecord {
            id: Uuid::new_v4().to_string(),
            project_id: project.id,
            title,
            description,
            target_date,
            status: MilestoneStatus::Upcoming.as_str().to_owned(),
            created_at: timestamp.clone(),
            updated_at: timestamp,
        };
        self.milestones.insert(&milestone)?;
        MilestoneSummary::from_record(&milestone)
    }

    pub fn update(
        &self,
        milestone_id: &str,
        title: &str,
        description: &str,
        target_date: Option<&str>,
    ) -> Result<MilestoneSummary, AppError> {
        let milestone = self.milestone(milestone_id)?;
        self.ensure_mutable(&milestone)?;
        let title = validate_title(title)?;
        let description = validate_description(description)?;
        let target_date = normalize_target_date(target_date)?;
        let timestamp = utc_timestamp()?;
        if !self.milestones.update_details(
            &milestone.id,
            &title,
            &description,
            target_date.as_deref(),
            &timestamp,
        )? {
            return Err(invalid_milestone("milestone could not be updated"));
        }
        MilestoneSummary::from_record(&self.milestone(&milestone.id)?)
    }

    pub fn set_status(
        &self,
        milestone_id: &str,
        status: &str,
    ) -> Result<MilestoneSummary, AppError> {
        let milestone = self.milestone(milestone_id)?;
        self.ensure_mutable(&milestone)?;
        let current = MilestoneStatus::parse(&milestone.status)
            .ok_or_else(|| invalid_milestone("status is invalid"))?;
        let requested =
            MilestoneStatus::parse(status).ok_or_else(|| invalid_milestone("status is invalid"))?;
        let timestamp = utc_timestamp()?;
        if !self
            .milestones
            .update_status(&milestone.id, requested.as_str(), &timestamp)?
        {
            return Err(invalid_milestone("milestone could not be updated"));
        }
        if current != requested {
            let summary = if milestone.title.is_empty() {
                format!(
                    "Milestone changed from {} to {}",
                    current.as_str(),
                    requested.as_str()
                )
            } else {
                format!(
                    "Milestone \"{}\" changed from {} to {}",
                    milestone.title,
                    current.as_str(),
                    requested.as_str()
                )
            };
            record_merlin_event_best_effort(
                self.database,
                &milestone.project_id,
                ActivityEventType::MilestoneStatusChanged,
                &summary,
                &timestamp,
                json!({
                    "milestoneId": milestone.id,
                    "from": current.as_str(),
                    "to": requested.as_str(),
                }),
            );
        }
        MilestoneSummary::from_record(&self.milestone(&milestone.id)?)
    }

    fn milestone(&self, milestone_id: &str) -> Result<MilestoneRecord, AppError> {
        self.milestones
            .get(milestone_id)?
            .ok_or_else(|| invalid_milestone("milestone does not exist"))
    }

    fn project(&self, project_id: &str) -> Result<ProjectRecord, AppError> {
        validate_project_id(project_id)?;
        self.projects
            .get(project_id)?
            .ok_or_else(|| invalid_milestone("project does not exist"))
    }

    fn ensure_mutable(&self, milestone: &MilestoneRecord) -> Result<(), AppError> {
        let project = self.project(&milestone.project_id)?;
        self.ensure_project_mutable(&project)
    }

    fn ensure_project_mutable(&self, project: &ProjectRecord) -> Result<(), AppError> {
        match ProjectStatus::parse(&project.status) {
            Some(ProjectStatus::Archived) => Err(invalid_milestone(
                "milestones for an archived project are read-only until the project is restored",
            )),
            Some(_) => Ok(()),
            None => Err(AppError::database()),
        }
    }
}

impl MilestoneSummary {
    fn from_record(milestone: &MilestoneRecord) -> Result<Self, AppError> {
        Ok(Self {
            id: milestone.id.clone(),
            project_id: milestone.project_id.clone(),
            title: milestone.title.clone(),
            description: milestone.description.clone(),
            target_date: milestone.target_date.clone(),
            status: MilestoneStatus::parse(&milestone.status).ok_or_else(AppError::database)?,
            created_at: milestone.created_at.clone(),
            updated_at: milestone.updated_at.clone(),
        })
    }
}

pub(crate) fn normalize_target_date(value: Option<&str>) -> Result<Option<String>, AppError> {
    normalize_date_only(value).map_err(|_| {
        invalid_milestone("target date must be a real calendar date in YYYY-MM-DD format")
    })
}

fn validate_title(value: &str) -> Result<String, AppError> {
    let value = value.trim();
    if value.len() > MAX_MILESTONE_TITLE_LENGTH || value.chars().any(char::is_control) {
        return Err(invalid_milestone("milestone title is invalid"));
    }
    Ok(value.to_owned())
}

fn validate_description(value: &str) -> Result<String, AppError> {
    let value = value.trim();
    if value.len() > MAX_MILESTONE_DESCRIPTION_LENGTH
        || value
            .chars()
            .any(|character| character.is_control() && !matches!(character, '\n' | '\r' | '\t'))
    {
        return Err(invalid_milestone("milestone description is invalid"));
    }
    Ok(value.to_owned())
}

fn validate_project_id(project_id: &str) -> Result<(), AppError> {
    let parsed =
        Uuid::parse_str(project_id).map_err(|_| invalid_milestone("invalid project ID"))?;
    if parsed.to_string() != project_id {
        return Err(invalid_milestone("invalid project ID"));
    }
    Ok(())
}

fn invalid_milestone(message: impl Into<String>) -> AppError {
    AppError::new(AppErrorCode::InvalidMilestone, message)
}

#[cfg(test)]
mod tests {
    use super::{
        normalize_target_date, validate_description, validate_title, MilestoneService,
        MilestoneStatus,
    };
    use crate::db::AppDatabase;
    use crate::error::AppErrorCode;
    use crate::services::projects::ProjectService;
    use crate::services::todos::normalize_due_date;

    #[test]
    fn every_milestone_status_parses_and_unknown_values_are_rejected() {
        for (value, expected) in [
            ("upcoming", MilestoneStatus::Upcoming),
            ("completed", MilestoneStatus::Completed),
            ("cancelled", MilestoneStatus::Cancelled),
        ] {
            assert_eq!(MilestoneStatus::parse(value), Some(expected));
        }
        for invalid in ["", "done", "cancelled ", "Cancelled", "archived"] {
            assert_eq!(MilestoneStatus::parse(invalid), None);
        }
    }

    #[test]
    fn every_status_transition_persists_without_an_extra_workflow() {
        let directory = tempfile::tempdir().expect("temporary data directory");
        let database = AppDatabase::open_in_data_dir(directory.path()).expect("open database");
        let project = ProjectService::new(&database)
            .create_project("Transition project", "")
            .expect("create project");
        let service = MilestoneService::new(&database);
        let milestone = service
            .create(&project.id, "Transition milestone", "", None)
            .expect("create milestone");
        let statuses = [
            MilestoneStatus::Upcoming,
            MilestoneStatus::Completed,
            MilestoneStatus::Cancelled,
        ];
        for from in statuses {
            service
                .set_status(&milestone.id, from.as_str())
                .expect("set starting status");
            for to in statuses {
                let updated = service
                    .set_status(&milestone.id, to.as_str())
                    .expect("any transition is accepted");
                assert_eq!(updated.status, to);
            }
        }
    }

    #[test]
    fn optional_titles_and_descriptions_are_bounded_and_trimmed() {
        assert_eq!(validate_title("   ").expect("empty title"), "");
        assert_eq!(validate_title("  Launch  ").expect("title"), "Launch");
        assert_eq!(
            validate_description("  Notes\nSecond line  ").expect("description"),
            "Notes\nSecond line"
        );
        assert_eq!(validate_description("").expect("empty description"), "");

        assert_eq!(
            validate_title(&"x".repeat(201))
                .expect_err("oversized title")
                .code,
            AppErrorCode::InvalidMilestone
        );
        assert_eq!(
            validate_title("bad\u{7f}title")
                .expect_err("control title")
                .code,
            AppErrorCode::InvalidMilestone
        );
        assert_eq!(
            validate_description(&"x".repeat(10_001))
                .expect_err("oversized description")
                .code,
            AppErrorCode::InvalidMilestone
        );
        assert_eq!(
            validate_description("bad\u{7f}description")
                .expect_err("control description")
                .code,
            AppErrorCode::InvalidMilestone
        );
    }

    #[test]
    fn milestone_and_todo_dates_accept_and_reject_the_same_values() {
        for value in [
            None,
            Some(""),
            Some("   "),
            Some("2024-02-29"),
            Some(" 2026-12-01 "),
            Some("2023-02-29"),
            Some("2026-13-01"),
            Some("2026-1-1"),
            Some("2026-11-31"),
            Some("2026-11-30T00:00:00Z"),
        ] {
            let todo = normalize_due_date(value);
            let milestone = normalize_target_date(value);
            assert_eq!(
                todo.is_ok(),
                milestone.is_ok(),
                "date agreement failed for {value:?}"
            );
            if let (Ok(todo), Ok(milestone)) = (todo, milestone) {
                assert_eq!(todo, milestone, "canonical date disagreement for {value:?}");
            }
        }
    }
}
