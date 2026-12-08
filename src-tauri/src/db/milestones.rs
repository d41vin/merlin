use std::cmp::Ordering;

use rusqlite::{params, OptionalExtension, Row};
use uuid::Uuid;

use crate::db::AppDatabase;
use crate::error::{AppError, AppErrorCode};

/// The next-milestone query is bounded. Because rows are returned in the same
/// deterministic order used by `next_upcoming_milestone`, a truncation can only
/// remove rows that are not the selected milestone.
const UPCOMING_QUERY_LIMIT: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MilestoneRecord {
    pub(crate) id: String,
    pub(crate) project_id: String,
    pub(crate) title: String,
    pub(crate) description: String,
    pub(crate) target_date: Option<String>,
    pub(crate) status: String,
    pub(crate) created_at: String,
    pub(crate) updated_at: String,
}

pub(crate) struct MilestonesRepository<'a> {
    database: &'a AppDatabase,
}

impl<'a> MilestonesRepository<'a> {
    pub(crate) fn new(database: &'a AppDatabase) -> Self {
        Self { database }
    }

    pub(crate) fn list(&self, project_id: &str) -> Result<Vec<MilestoneRecord>, AppError> {
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {MILESTONE_COLUMNS} FROM milestones WHERE project_id = ?1 \
             ORDER BY CASE status WHEN 'upcoming' THEN 0 WHEN 'completed' THEN 1 ELSE 2 END, \
                CASE WHEN target_date IS NULL THEN 1 ELSE 0 END, target_date, created_at, id"
        ))?;
        let rows = statement.query_map(params![project_id], milestone_from_row)?;
        let mut milestones = Vec::new();
        for milestone in rows {
            milestones.push(milestone?);
        }
        Ok(milestones)
    }

    pub(crate) fn list_upcoming(&self, project_id: &str) -> Result<Vec<MilestoneRecord>, AppError> {
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {MILESTONE_COLUMNS} FROM milestones \
             WHERE project_id = ?1 AND status = 'upcoming' \
             ORDER BY CASE WHEN target_date IS NULL THEN 1 ELSE 0 END, target_date, created_at, id \
             LIMIT ?2"
        ))?;
        let rows = statement.query_map(
            params![project_id, UPCOMING_QUERY_LIMIT as i64],
            milestone_from_row,
        )?;
        let mut milestones = Vec::new();
        for milestone in rows {
            milestones.push(milestone?);
        }
        Ok(milestones)
    }

    /// Global upcoming milestones with a known target date on or before the
    /// supplied canonical calendar date. Project archive filtering is applied
    /// by the caller against the canonical project list.
    pub(crate) fn list_upcoming_target_on_or_before(
        &self,
        cutoff_date: &str,
    ) -> Result<Vec<MilestoneRecord>, AppError> {
        let connection = self.database.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {MILESTONE_COLUMNS} FROM milestones \
             WHERE status = 'upcoming' AND target_date IS NOT NULL AND target_date <= ?1 \
             ORDER BY target_date, created_at, id"
        ))?;
        let rows = statement.query_map(params![cutoff_date], milestone_from_row)?;
        let mut milestones = Vec::new();
        for milestone in rows {
            milestones.push(milestone?);
        }
        Ok(milestones)
    }

    pub(crate) fn get(&self, milestone_id: &str) -> Result<Option<MilestoneRecord>, AppError> {
        validate_milestone_id(milestone_id)?;
        let connection = self.database.lock()?;
        Ok(connection
            .query_row(
                &format!("SELECT {MILESTONE_COLUMNS} FROM milestones WHERE id = ?1"),
                params![milestone_id],
                milestone_from_row,
            )
            .optional()?)
    }

    pub(crate) fn insert(&self, milestone: &MilestoneRecord) -> Result<(), AppError> {
        validate_milestone_id(&milestone.id)?;
        let connection = self.database.lock()?;
        connection.execute(
            "INSERT INTO milestones (\
                id, project_id, title, description, target_date, status, created_at, updated_at\
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                milestone.id,
                milestone.project_id,
                milestone.title,
                milestone.description,
                milestone.target_date,
                milestone.status,
                milestone.created_at,
                milestone.updated_at,
            ],
        )?;
        Ok(())
    }

    pub(crate) fn update_details(
        &self,
        milestone_id: &str,
        title: &str,
        description: &str,
        target_date: Option<&str>,
        timestamp: &str,
    ) -> Result<bool, AppError> {
        validate_milestone_id(milestone_id)?;
        let connection = self.database.lock()?;
        let affected = connection.execute(
            "UPDATE milestones SET title = ?2, description = ?3, target_date = ?4, updated_at = ?5 \
             WHERE id = ?1",
            params![milestone_id, title, description, target_date, timestamp],
        )?;
        Ok(affected == 1)
    }

    pub(crate) fn update_status(
        &self,
        milestone_id: &str,
        status: &str,
        timestamp: &str,
    ) -> Result<bool, AppError> {
        validate_milestone_id(milestone_id)?;
        let connection = self.database.lock()?;
        let affected = connection.execute(
            "UPDATE milestones SET status = ?2, updated_at = ?3 WHERE id = ?1",
            params![milestone_id, status, timestamp],
        )?;
        Ok(affected == 1)
    }
}

const MILESTONE_COLUMNS: &str = "id, project_id, title, description, target_date, status, \
    created_at, updated_at";

fn milestone_from_row(row: &Row<'_>) -> rusqlite::Result<MilestoneRecord> {
    Ok(MilestoneRecord {
        id: row.get(0)?,
        project_id: row.get(1)?,
        title: row.get(2)?,
        description: row.get(3)?,
        target_date: row.get(4)?,
        status: row.get(5)?,
        created_at: row.get(6)?,
        updated_at: row.get(7)?,
    })
}

fn validate_milestone_id(milestone_id: &str) -> Result<(), AppError> {
    let parsed = Uuid::parse_str(milestone_id)
        .map_err(|_| AppError::new(AppErrorCode::InvalidMilestone, "invalid milestone ID"))?;
    if parsed.to_string() != milestone_id {
        return Err(AppError::new(
            AppErrorCode::InvalidMilestone,
            "invalid milestone ID",
        ));
    }
    Ok(())
}

/// Selects the next upcoming milestone without relying on SQL ordering:
/// dated milestones win over undated ones, the earliest target date wins, and
/// `created_at` then `id` break ties. Completed and cancelled rows are excluded.
pub(crate) fn next_upcoming_milestone(milestones: &[MilestoneRecord]) -> Option<&MilestoneRecord> {
    milestones
        .iter()
        .filter(|milestone| milestone.status == "upcoming")
        .min_by(|left, right| compare_next_milestone(left, right))
}

fn compare_next_milestone(left: &MilestoneRecord, right: &MilestoneRecord) -> Ordering {
    match (left.target_date.as_deref(), right.target_date.as_deref()) {
        (Some(left_date), Some(right_date)) => left_date
            .cmp(right_date)
            .then_with(|| left.created_at.cmp(&right.created_at))
            .then_with(|| left.id.cmp(&right.id)),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => left
            .created_at
            .cmp(&right.created_at)
            .then_with(|| left.id.cmp(&right.id)),
    }
}

#[cfg(test)]
mod tests {
    use super::{next_upcoming_milestone, MilestoneRecord};

    fn milestone(
        id: &str,
        status: &str,
        target_date: Option<&str>,
        created_at: &str,
    ) -> MilestoneRecord {
        MilestoneRecord {
            id: id.to_owned(),
            project_id: "11111111-1111-4111-8111-111111111111".to_owned(),
            title: id.to_owned(),
            description: String::new(),
            target_date: target_date.map(str::to_owned),
            status: status.to_owned(),
            created_at: created_at.to_owned(),
            updated_at: created_at.to_owned(),
        }
    }

    #[test]
    fn dated_upcoming_milestones_win_and_the_earliest_target_date_is_selected() {
        let milestones = [
            milestone("undated", "upcoming", None, "2026-01-01T00:00:00Z"),
            milestone(
                "later",
                "upcoming",
                Some("2026-12-20"),
                "2026-01-01T00:00:00Z",
            ),
            milestone(
                "earlier",
                "upcoming",
                Some("2026-12-01"),
                "2026-06-01T00:00:00Z",
            ),
        ];
        assert_eq!(
            next_upcoming_milestone(&milestones).map(|value| value.id.as_str()),
            Some("earlier")
        );
    }

    #[test]
    fn creation_time_then_id_break_equal_date_and_undated_ties() {
        let dated = [
            milestone(
                "bbbb",
                "upcoming",
                Some("2026-12-01"),
                "2026-01-02T00:00:00Z",
            ),
            milestone(
                "aaaa",
                "upcoming",
                Some("2026-12-01"),
                "2026-01-01T00:00:00Z",
            ),
            milestone(
                "cccc",
                "upcoming",
                Some("2026-12-01"),
                "2026-01-01T00:00:00Z",
            ),
        ];
        assert_eq!(
            next_upcoming_milestone(&dated).map(|value| value.id.as_str()),
            Some("aaaa")
        );

        let undated = [
            milestone("zzzz", "upcoming", None, "2026-01-02T00:00:00Z"),
            milestone("dddd", "upcoming", None, "2026-01-01T00:00:00Z"),
            milestone("cccc", "upcoming", None, "2026-01-01T00:00:00Z"),
        ];
        assert_eq!(
            next_upcoming_milestone(&undated).map(|value| value.id.as_str()),
            Some("cccc")
        );
    }

    #[test]
    fn undated_milestones_are_a_fallback_only_when_no_dated_upcoming_exists() {
        let milestones = [
            milestone("undated-first", "upcoming", None, "2026-01-01T00:00:00Z"),
            milestone("undated-later", "upcoming", None, "2026-02-01T00:00:00Z"),
        ];
        assert_eq!(
            next_upcoming_milestone(&milestones).map(|value| value.id.as_str()),
            Some("undated-first")
        );

        let with_dated = [
            milestone(
                "dated",
                "upcoming",
                Some("2027-01-01"),
                "2026-12-01T00:00:00Z",
            ),
            milestone("undated", "upcoming", None, "2026-01-01T00:00:00Z"),
        ];
        assert_eq!(
            next_upcoming_milestone(&with_dated).map(|value| value.id.as_str()),
            Some("dated")
        );
    }

    #[test]
    fn completed_and_cancelled_milestones_are_never_next_and_empty_input_is_null() {
        let milestones = [
            milestone(
                "completed",
                "completed",
                Some("2026-01-01"),
                "2026-01-01T00:00:00Z",
            ),
            milestone(
                "cancelled",
                "cancelled",
                Some("2026-01-02"),
                "2026-01-01T00:00:00Z",
            ),
        ];
        assert!(next_upcoming_milestone(&milestones).is_none());
        assert!(next_upcoming_milestone(&[]).is_none());
    }
}
