use crate::error::{AppError, AppErrorCode};
use crate::services::projects::ProjectStatus;

pub(crate) const MAX_ARCHIVE_REASON_LENGTH: usize = 2_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ArchiveTransition {
    pub(crate) archived_at: String,
    pub(crate) archive_reason: Option<String>,
    pub(crate) status_before_archive: ProjectStatus,
}

/// Direct editing keeps the three non-archived states. Archiving and restoring are explicit
/// actions, and an archived project must be restored before its details can be edited.
pub(crate) fn direct_edit_status(
    current: ProjectStatus,
    requested: ProjectStatus,
) -> Result<ProjectStatus, AppError> {
    if current == ProjectStatus::Archived {
        return Err(invalid_lifecycle(
            "archived projects must be restored before their details are edited",
        ));
    }
    if requested == ProjectStatus::Archived {
        return Err(invalid_lifecycle(
            "use the archive action to archive a project",
        ));
    }
    Ok(requested)
}

pub(crate) fn archive(
    current: ProjectStatus,
    reason: Option<&str>,
    timestamp: String,
) -> Result<ArchiveTransition, AppError> {
    if current == ProjectStatus::Archived {
        return Err(invalid_lifecycle("project is already archived"));
    }
    Ok(ArchiveTransition {
        archived_at: timestamp,
        archive_reason: normalize_archive_reason(reason)?,
        status_before_archive: current,
    })
}

/// Legacy archived rows may lack a pre-archive status. Restore falls back to Planned for a missing,
/// malformed, or archived value so the operation remains deterministic.
pub(crate) fn restore(
    current: ProjectStatus,
    status_before_archive: Option<&str>,
) -> Result<ProjectStatus, AppError> {
    if current != ProjectStatus::Archived {
        return Err(invalid_lifecycle(
            "only an archived project can be restored",
        ));
    }
    Ok(status_before_archive
        .and_then(ProjectStatus::parse)
        .filter(|status| *status != ProjectStatus::Archived)
        .unwrap_or(ProjectStatus::Planned))
}

fn normalize_archive_reason(reason: Option<&str>) -> Result<Option<String>, AppError> {
    let Some(reason) = reason else {
        return Ok(None);
    };
    let reason = reason.trim();
    if reason.is_empty() {
        return Ok(None);
    }
    if reason.len() > MAX_ARCHIVE_REASON_LENGTH || reason.chars().any(char::is_control) {
        return Err(invalid_lifecycle("archive reason is invalid"));
    }
    Ok(Some(reason.to_owned()))
}

fn invalid_lifecycle(message: &str) -> AppError {
    AppError::new(AppErrorCode::InvalidProject, message)
}

#[cfg(test)]
mod tests {
    use super::{archive, direct_edit_status, normalize_archive_reason, restore};
    use crate::error::AppErrorCode;
    use crate::services::projects::ProjectStatus;

    #[test]
    fn direct_edits_allow_only_the_three_current_statuses() {
        for requested in [
            ProjectStatus::Planned,
            ProjectStatus::Active,
            ProjectStatus::Passive,
        ] {
            for current in [
                ProjectStatus::Planned,
                ProjectStatus::Active,
                ProjectStatus::Passive,
            ] {
                assert_eq!(
                    direct_edit_status(current, requested).expect("direct status change"),
                    requested
                );
            }
        }
    }

    #[test]
    fn direct_edits_reject_archived_projects_and_the_archived_status() {
        let archived_current = direct_edit_status(ProjectStatus::Archived, ProjectStatus::Active)
            .expect_err("archived project edits must be rejected");
        assert_eq!(archived_current.code, AppErrorCode::InvalidProject);

        let archived_request = direct_edit_status(ProjectStatus::Active, ProjectStatus::Archived)
            .expect_err("archived status must use the archive action");
        assert_eq!(archived_request.code, AppErrorCode::InvalidProject);
    }

    #[test]
    fn archive_records_the_previous_status_and_trims_the_reason() {
        let transition = archive(
            ProjectStatus::Passive,
            Some("  waiting on a client review  "),
            "2026-12-01T10:00:00Z".to_owned(),
        )
        .expect("archive transition");
        assert_eq!(transition.archived_at, "2026-12-01T10:00:00Z");
        assert_eq!(
            transition.archive_reason.as_deref(),
            Some("waiting on a client review")
        );
        assert_eq!(transition.status_before_archive, ProjectStatus::Passive);
    }

    #[test]
    fn archive_reasons_are_optional_bounded_and_control_free() {
        assert_eq!(normalize_archive_reason(None).expect("empty reason"), None);
        assert_eq!(
            normalize_archive_reason(Some("   ")).expect("blank reason"),
            None
        );
        assert!(normalize_archive_reason(Some("future work")).is_ok());
        assert!(normalize_archive_reason(Some(&"x".repeat(2_001))).is_err());
        assert!(normalize_archive_reason(Some("bad\nreason")).is_err());
    }

    #[test]
    fn archive_rejects_an_already_archived_project() {
        let error = archive(
            ProjectStatus::Archived,
            Some("again"),
            "2026-12-01T10:00:00Z".to_owned(),
        )
        .expect_err("archive must reject archived projects");
        assert_eq!(error.code, AppErrorCode::InvalidProject);
    }

    #[test]
    fn restore_uses_the_stored_status_or_the_deterministic_planned_fallback() {
        assert_eq!(
            restore(ProjectStatus::Archived, Some("active")).expect("restore"),
            ProjectStatus::Active
        );
        assert_eq!(
            restore(ProjectStatus::Archived, Some("passive")).expect("restore"),
            ProjectStatus::Passive
        );
        assert_eq!(
            restore(ProjectStatus::Archived, Some("planned")).expect("restore"),
            ProjectStatus::Planned
        );
        assert_eq!(
            restore(ProjectStatus::Archived, None).expect("legacy restore"),
            ProjectStatus::Planned
        );
        assert_eq!(
            restore(ProjectStatus::Archived, Some("archived")).expect("malformed restore"),
            ProjectStatus::Planned
        );
        assert_eq!(
            restore(ProjectStatus::Archived, Some("unknown")).expect("malformed restore"),
            ProjectStatus::Planned
        );
    }

    #[test]
    fn restore_rejects_a_non_archived_project() {
        let error = restore(ProjectStatus::Active, Some("active"))
            .expect_err("restore must reject a current project");
        assert_eq!(error.code, AppErrorCode::InvalidProject);
    }
}
