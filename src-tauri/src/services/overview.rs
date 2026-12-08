use std::collections::{BTreeMap, HashMap};

use serde::Serialize;
use time::format_description::well_known::Rfc3339;
use time::macros::format_description;
use time::{Date, Duration, OffsetDateTime, UtcOffset};

use crate::db::conflicts::SyncConflictRepository;
use crate::db::milestones::MilestonesRepository;
use crate::db::sync::SyncState;
use crate::db::todos::TodosRepository;
use crate::db::AppDatabase;
use crate::error::{AppError, AppErrorCode};
use crate::services::allowances::AllowanceSummary;
use crate::services::date::normalize_date_only;
use crate::services::milestones::MilestoneStatus;
use crate::services::projects::{ProjectService, ProjectStatus};
use crate::services::resources::{
    OwnershipStatus, ReadinessState, ResourceListFilters, ResourceService, ResourceSummary,
};
use crate::services::todos::TodoStatus;

/// The accepted seven-day window used by the existing allowance `expiring`
/// flag and by potential-resource claim deadlines.
pub const ATTENTION_WINDOW_DAYS: i64 = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OverviewAttentionKind {
    SyncRecoveryRequired,
    SyncConflictsOpen,
    ResourceExpiring,
    ResourceClaimDeadline,
    TodoDue,
    MilestoneUpcoming,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverviewSummary {
    pub active_project_count: usize,
    pub resource_count: usize,
    pub attention_count: usize,
}

/// One factual attention row. Missing values stay `None`; no date is replaced
/// by zero or by the supplied local date.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverviewAttentionItem {
    pub kind: OverviewAttentionKind,
    pub id: String,
    pub title: String,
    pub project_id: Option<String>,
    pub resource_id: Option<String>,
    pub due_date: Option<String>,
    pub target_date: Option<String>,
    pub expires_at: Option<String>,
    pub conflict_count: Option<usize>,
    pub readiness: Option<ReadinessState>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverviewSnapshot {
    pub summary: OverviewSummary,
    pub attention_items: Vec<OverviewAttentionItem>,
}

pub struct OverviewService<'a> {
    database: &'a AppDatabase,
}

impl<'a> OverviewService<'a> {
    pub fn new(database: &'a AppDatabase) -> Self {
        Self { database }
    }

    pub fn snapshot(&self, today: &str) -> Result<OverviewSnapshot, AppError> {
        self.snapshot_at(today, OffsetDateTime::now_utc())
    }

    /// Deterministic entry point. Production passes the accepted current
    /// instant; tests pass a fixed instant.
    pub fn snapshot_at(
        &self,
        today: &str,
        now: OffsetDateTime,
    ) -> Result<OverviewSnapshot, AppError> {
        let today = normalize_date_only(Some(today))
            .map_err(|_| invalid_today())?
            .ok_or_else(invalid_today)?;
        let today_date = parse_date(&today)?;
        let cutoff_date = today_date
            .checked_add(Duration::days(ATTENTION_WINDOW_DAYS))
            .ok_or_else(invalid_today)?;
        let cutoff = format_date(cutoff_date)?;

        let project_service = ProjectService::new(self.database);
        let resource_service = ResourceService::new(self.database);
        let projects = project_service.list_projects()?;
        let resources = resource_service.list_at(&ResourceListFilters::default(), now)?;
        let allowances = resource_service.list_allowance_summaries_at(now)?;
        let todos = TodosRepository::new(self.database).list_open_due_on_or_before(&today)?;
        let milestones =
            MilestonesRepository::new(self.database).list_upcoming_target_on_or_before(&cutoff)?;
        let sync_operations = self.database.list_incomplete_sync_operations()?;
        let conflict_counts = SyncConflictRepository::new(self.database).count_open_by_project()?;

        let active_project_count = projects
            .iter()
            .filter(|project| project.status == ProjectStatus::Active)
            .count();
        let resource_count = resources
            .iter()
            .filter(|resource| resource.ownership != OwnershipStatus::Archived)
            .count();

        let attention_projects: Vec<AttentionProject> = projects
            .iter()
            .map(|project| AttentionProject {
                id: project.id.clone(),
                name: project.name.clone(),
                status: project.status,
            })
            .collect();
        let attention_resources = map_resources(&resources, &allowances)?;
        let attention_todos = map_todos(&todos)?;
        let attention_milestones = map_milestones(&milestones)?;
        let attention_sync_operations = sync_operations
            .iter()
            .filter_map(|operation| {
                operation
                    .project_id
                    .as_ref()
                    .map(|project_id| AttentionSyncOperation {
                        project_id: project_id.clone(),
                        state: operation.state,
                    })
            })
            .collect::<Vec<_>>();
        let attention_conflicts = conflict_counts
            .into_iter()
            .map(|(project_id, count)| AttentionConflictGroup { project_id, count })
            .collect::<Vec<_>>();

        let attention_items = derive_attention(
            today_date,
            now,
            &attention_projects,
            &attention_resources,
            &attention_todos,
            &attention_milestones,
            &attention_sync_operations,
            &attention_conflicts,
        )?;

        Ok(OverviewSnapshot {
            summary: OverviewSummary {
                active_project_count,
                resource_count,
                attention_count: attention_items.len(),
            },
            attention_items,
        })
    }
}

struct AttentionProject {
    id: String,
    name: String,
    status: ProjectStatus,
}

struct AttentionAllowance {
    id: String,
    expiring: bool,
    expires_at: Option<OffsetDateTime>,
}

struct AttentionResource {
    id: String,
    name: String,
    ownership: OwnershipStatus,
    readiness: ReadinessState,
    allowances: Vec<AttentionAllowance>,
}

struct AttentionTodo {
    id: String,
    project_id: Option<String>,
    title: String,
    status: TodoStatus,
    due_date: Option<Date>,
}

struct AttentionMilestone {
    id: String,
    project_id: String,
    title: String,
    status: MilestoneStatus,
    target_date: Option<Date>,
}

struct AttentionSyncOperation {
    project_id: String,
    state: SyncState,
}

struct AttentionConflictGroup {
    project_id: String,
    count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct AttentionOrder {
    bucket: u8,
    instant: i128,
    kind: u8,
    id: String,
    title: String,
}

struct DerivedAttention {
    order: AttentionOrder,
    item: OverviewAttentionItem,
}

#[allow(clippy::too_many_arguments)]
fn derive_attention(
    today: Date,
    now: OffsetDateTime,
    projects: &[AttentionProject],
    resources: &[AttentionResource],
    todos: &[AttentionTodo],
    milestones: &[AttentionMilestone],
    sync_operations: &[AttentionSyncOperation],
    conflict_groups: &[AttentionConflictGroup],
) -> Result<Vec<OverviewAttentionItem>, AppError> {
    let cutoff_date = today
        .checked_add(Duration::days(ATTENTION_WINDOW_DAYS))
        .ok_or_else(invalid_stored_overview_data)?;
    let project_by_id: HashMap<&str, &AttentionProject> = projects
        .iter()
        .map(|project| (project.id.as_str(), project))
        .collect();
    let live_project = |project_id: &str| {
        project_by_id
            .get(project_id)
            .is_some_and(|project| project.status != ProjectStatus::Archived)
    };

    let mut derived = Vec::new();

    let mut recovery_projects = BTreeMap::new();
    for operation in sync_operations {
        if operation.state != SyncState::RecoveryRequired {
            continue;
        }
        if !live_project(&operation.project_id) {
            continue;
        }
        recovery_projects.insert(operation.project_id.as_str(), ());
    }
    for project_id in recovery_projects.keys() {
        let project = project_by_id
            .get(project_id)
            .ok_or_else(invalid_stored_overview_data)?;
        push_attention(
            &mut derived,
            OverviewAttentionItem {
                kind: OverviewAttentionKind::SyncRecoveryRequired,
                id: (*project_id).to_owned(),
                title: project.name.clone(),
                project_id: Some((*project_id).to_owned()),
                resource_id: None,
                due_date: None,
                target_date: None,
                expires_at: None,
                conflict_count: None,
                readiness: None,
            },
            AttentionOrder {
                bucket: 0,
                instant: i128::MIN,
                kind: kind_rank(OverviewAttentionKind::SyncRecoveryRequired),
                id: (*project_id).to_owned(),
                title: project.name.clone(),
            },
        );
    }

    let mut conflict_totals: BTreeMap<&str, usize> = BTreeMap::new();
    for group in conflict_groups {
        if group.count == 0 || !live_project(&group.project_id) {
            continue;
        }
        let total = conflict_totals
            .entry(group.project_id.as_str())
            .or_insert(0);
        *total = total.saturating_add(group.count);
    }
    for (project_id, count) in conflict_totals {
        let project = project_by_id
            .get(project_id)
            .ok_or_else(invalid_stored_overview_data)?;
        push_attention(
            &mut derived,
            OverviewAttentionItem {
                kind: OverviewAttentionKind::SyncConflictsOpen,
                id: project_id.to_owned(),
                title: project.name.clone(),
                project_id: Some(project_id.to_owned()),
                resource_id: None,
                due_date: None,
                target_date: None,
                expires_at: None,
                conflict_count: Some(count),
                readiness: None,
            },
            AttentionOrder {
                bucket: 0,
                instant: i128::MIN,
                kind: kind_rank(OverviewAttentionKind::SyncConflictsOpen),
                id: project_id.to_owned(),
                title: project.name.clone(),
            },
        );
    }

    for resource in resources {
        if resource.ownership == OwnershipStatus::Archived {
            continue;
        }
        match resource.ownership {
            OwnershipStatus::Owned => {
                let earliest_expiry = resource
                    .allowances
                    .iter()
                    .filter(|allowance| allowance.expiring)
                    .filter_map(|allowance| allowance.expires_at)
                    .min();
                let Some(expires_at) = earliest_expiry else {
                    continue;
                };
                push_attention(
                    &mut derived,
                    OverviewAttentionItem {
                        kind: OverviewAttentionKind::ResourceExpiring,
                        id: resource.id.clone(),
                        title: resource.name.clone(),
                        project_id: None,
                        resource_id: Some(resource.id.clone()),
                        due_date: None,
                        target_date: None,
                        expires_at: Some(format_timestamp(expires_at)?),
                        conflict_count: None,
                        readiness: Some(resource.readiness),
                    },
                    AttentionOrder {
                        bucket: 1,
                        instant: expires_at.unix_timestamp_nanos(),
                        kind: kind_rank(OverviewAttentionKind::ResourceExpiring),
                        id: resource.id.clone(),
                        title: resource.name.clone(),
                    },
                );
            }
            OwnershipStatus::Potential => {
                let window_end = now + Duration::days(ATTENTION_WINDOW_DAYS);
                for allowance in &resource.allowances {
                    let Some(expires_at) = allowance.expires_at else {
                        continue;
                    };
                    if expires_at > window_end {
                        continue;
                    }
                    push_attention(
                        &mut derived,
                        OverviewAttentionItem {
                            kind: OverviewAttentionKind::ResourceClaimDeadline,
                            id: allowance.id.clone(),
                            title: resource.name.clone(),
                            project_id: None,
                            resource_id: Some(resource.id.clone()),
                            due_date: None,
                            target_date: None,
                            expires_at: Some(format_timestamp(expires_at)?),
                            conflict_count: None,
                            readiness: Some(resource.readiness),
                        },
                        AttentionOrder {
                            bucket: 1,
                            instant: expires_at.unix_timestamp_nanos(),
                            kind: kind_rank(OverviewAttentionKind::ResourceClaimDeadline),
                            id: allowance.id.clone(),
                            title: resource.name.clone(),
                        },
                    );
                }
            }
            OwnershipStatus::Archived => {}
        }
    }

    for todo in todos {
        if todo.status == TodoStatus::Done {
            continue;
        }
        let Some(due_date) = todo.due_date else {
            continue;
        };
        if due_date > today {
            continue;
        }
        if todo
            .project_id
            .as_deref()
            .is_some_and(|project_id| !live_project(project_id))
        {
            continue;
        }
        push_attention(
            &mut derived,
            OverviewAttentionItem {
                kind: OverviewAttentionKind::TodoDue,
                id: todo.id.clone(),
                title: todo.title.clone(),
                project_id: todo.project_id.clone(),
                resource_id: None,
                due_date: Some(format_date(due_date)?),
                target_date: None,
                expires_at: None,
                conflict_count: None,
                readiness: None,
            },
            AttentionOrder {
                bucket: 1,
                instant: due_date.midnight().assume_utc().unix_timestamp_nanos(),
                kind: kind_rank(OverviewAttentionKind::TodoDue),
                id: todo.id.clone(),
                title: todo.title.clone(),
            },
        );
    }

    for milestone in milestones {
        if milestone.status != MilestoneStatus::Upcoming {
            continue;
        }
        let Some(target_date) = milestone.target_date else {
            continue;
        };
        if target_date > cutoff_date || !live_project(&milestone.project_id) {
            continue;
        }
        push_attention(
            &mut derived,
            OverviewAttentionItem {
                kind: OverviewAttentionKind::MilestoneUpcoming,
                id: milestone.id.clone(),
                title: milestone.title.clone(),
                project_id: Some(milestone.project_id.clone()),
                resource_id: None,
                due_date: None,
                target_date: Some(format_date(target_date)?),
                expires_at: None,
                conflict_count: None,
                readiness: None,
            },
            AttentionOrder {
                bucket: 1,
                instant: target_date.midnight().assume_utc().unix_timestamp_nanos(),
                kind: kind_rank(OverviewAttentionKind::MilestoneUpcoming),
                id: milestone.id.clone(),
                title: milestone.title.clone(),
            },
        );
    }

    derived.sort_by(|left, right| left.order.cmp(&right.order));
    Ok(derived.into_iter().map(|entry| entry.item).collect())
}

fn push_attention(
    derived: &mut Vec<DerivedAttention>,
    item: OverviewAttentionItem,
    order: AttentionOrder,
) {
    derived.push(DerivedAttention { order, item });
}

fn kind_rank(kind: OverviewAttentionKind) -> u8 {
    match kind {
        OverviewAttentionKind::SyncRecoveryRequired => 0,
        OverviewAttentionKind::SyncConflictsOpen => 1,
        OverviewAttentionKind::ResourceExpiring => 2,
        OverviewAttentionKind::ResourceClaimDeadline => 3,
        OverviewAttentionKind::TodoDue => 4,
        OverviewAttentionKind::MilestoneUpcoming => 5,
    }
}

fn map_resources(
    resources: &[ResourceSummary],
    allowances: &[AllowanceSummary],
) -> Result<Vec<AttentionResource>, AppError> {
    let mut allowances_by_resource: HashMap<&str, Vec<&AllowanceSummary>> = HashMap::new();
    for allowance in allowances {
        allowances_by_resource
            .entry(allowance.resource_id.as_str())
            .or_default()
            .push(allowance);
    }
    resources
        .iter()
        .map(|resource| {
            let mapped_allowances = allowances_by_resource
                .get(resource.id.as_str())
                .map(|values| values.as_slice())
                .unwrap_or(&[])
                .iter()
                .map(|allowance| {
                    Ok(AttentionAllowance {
                        id: allowance.id.clone(),
                        expiring: allowance.expiring,
                        expires_at: allowance
                            .expires_at
                            .as_deref()
                            .map(parse_timestamp)
                            .transpose()?,
                    })
                })
                .collect::<Result<Vec<_>, AppError>>()?;
            Ok(AttentionResource {
                id: resource.id.clone(),
                name: resource.name.clone(),
                ownership: resource.ownership,
                readiness: resource.readiness,
                allowances: mapped_allowances,
            })
        })
        .collect()
}

fn map_todos(todos: &[crate::db::todos::TodoRecord]) -> Result<Vec<AttentionTodo>, AppError> {
    todos
        .iter()
        .map(|todo| {
            Ok(AttentionTodo {
                id: todo.id.clone(),
                project_id: todo.project_id.clone(),
                title: todo.title.clone(),
                status: TodoStatus::parse(&todo.status).ok_or_else(invalid_stored_overview_data)?,
                due_date: todo.due_at.as_deref().map(parse_date).transpose()?,
            })
        })
        .collect()
}

fn map_milestones(
    milestones: &[crate::db::milestones::MilestoneRecord],
) -> Result<Vec<AttentionMilestone>, AppError> {
    milestones
        .iter()
        .map(|milestone| {
            Ok(AttentionMilestone {
                id: milestone.id.clone(),
                project_id: milestone.project_id.clone(),
                title: milestone.title.clone(),
                status: MilestoneStatus::parse(&milestone.status)
                    .ok_or_else(invalid_stored_overview_data)?,
                target_date: milestone
                    .target_date
                    .as_deref()
                    .map(parse_date)
                    .transpose()?,
            })
        })
        .collect()
}

fn parse_date(value: &str) -> Result<Date, AppError> {
    Date::parse(value, format_description!("[year]-[month]-[day]"))
        .map_err(|_| invalid_stored_overview_data())
}

fn format_date(date: Date) -> Result<String, AppError> {
    date.format(format_description!("[year]-[month]-[day]"))
        .map_err(|_| invalid_stored_overview_data())
}

fn parse_timestamp(value: &str) -> Result<OffsetDateTime, AppError> {
    OffsetDateTime::parse(value, &Rfc3339)
        .map(|timestamp| timestamp.to_offset(UtcOffset::UTC))
        .map_err(|_| invalid_stored_overview_data())
}

fn format_timestamp(value: OffsetDateTime) -> Result<String, AppError> {
    value
        .format(&Rfc3339)
        .map_err(|_| invalid_stored_overview_data())
}

fn invalid_today() -> AppError {
    AppError::new(
        AppErrorCode::InvalidOverview,
        "today must be a real calendar date in YYYY-MM-DD format",
    )
}

fn invalid_stored_overview_data() -> AppError {
    AppError::new(
        AppErrorCode::InvalidOverview,
        "stored overview data is invalid",
    )
}

#[cfg(test)]
mod tests {
    use super::{
        derive_attention, AttentionAllowance, AttentionConflictGroup, AttentionMilestone,
        AttentionProject, AttentionResource, AttentionSyncOperation, AttentionTodo,
        OverviewAttentionKind,
    };
    use crate::db::sync::SyncState;
    use crate::services::milestones::MilestoneStatus;
    use crate::services::projects::ProjectStatus;
    use crate::services::resources::{OwnershipStatus, ReadinessState};
    use crate::services::todos::TodoStatus;
    use time::macros::{date, datetime};
    use time::{Duration, OffsetDateTime};

    const OWNED: ReadinessState = ReadinessState::Available;

    fn active_project() -> AttentionProject {
        project("project-a", "Project A", ProjectStatus::Active)
    }

    fn project(id: &str, name: &str, status: ProjectStatus) -> AttentionProject {
        AttentionProject {
            id: id.to_owned(),
            name: name.to_owned(),
            status,
        }
    }

    fn allowance(
        id: &str,
        expiring: bool,
        expires_at: Option<OffsetDateTime>,
    ) -> AttentionAllowance {
        AttentionAllowance {
            id: id.to_owned(),
            expiring,
            expires_at,
        }
    }

    fn resource(
        id: &str,
        name: &str,
        ownership: OwnershipStatus,
        readiness: ReadinessState,
        allowances: Vec<AttentionAllowance>,
    ) -> AttentionResource {
        AttentionResource {
            id: id.to_owned(),
            name: name.to_owned(),
            ownership,
            readiness,
            allowances,
        }
    }

    fn todo(
        id: &str,
        project_id: Option<&str>,
        title: &str,
        status: TodoStatus,
        due_date: Option<time::Date>,
    ) -> AttentionTodo {
        AttentionTodo {
            id: id.to_owned(),
            project_id: project_id.map(str::to_owned),
            title: title.to_owned(),
            status,
            due_date,
        }
    }

    fn milestone(
        id: &str,
        project_id: &str,
        title: &str,
        status: MilestoneStatus,
        target_date: Option<time::Date>,
    ) -> AttentionMilestone {
        AttentionMilestone {
            id: id.to_owned(),
            project_id: project_id.to_owned(),
            title: title.to_owned(),
            status,
            target_date,
        }
    }

    fn sync_operation(project_id: &str, state: SyncState) -> AttentionSyncOperation {
        AttentionSyncOperation {
            project_id: project_id.to_owned(),
            state,
        }
    }

    fn conflict(project_id: &str, count: usize) -> AttentionConflictGroup {
        AttentionConflictGroup {
            project_id: project_id.to_owned(),
            count,
        }
    }

    fn derive(
        now: OffsetDateTime,
        projects: &[AttentionProject],
        resources: &[AttentionResource],
        todos: &[AttentionTodo],
        milestones: &[AttentionMilestone],
        sync_operations: &[AttentionSyncOperation],
        conflicts: &[AttentionConflictGroup],
    ) -> Vec<super::OverviewAttentionItem> {
        derive_attention(
            now.date(),
            now,
            projects,
            resources,
            todos,
            milestones,
            sync_operations,
            conflicts,
        )
        .expect("attention derivation")
    }

    #[test]
    fn eligibility_covers_due_soon_and_past_dates_with_exact_boundaries() {
        let now = datetime!(2026-12-09 12:00:00 UTC);
        let projects = [active_project()];
        let resources = [
            resource(
                "owned-expiring",
                "Owned expiring",
                OwnershipStatus::Owned,
                OWNED,
                vec![allowance("a-owned", true, Some(now + Duration::days(2)))],
            ),
            resource(
                "owned-not-expiring",
                "Owned not expiring",
                OwnershipStatus::Owned,
                OWNED,
                vec![allowance(
                    "a-not-expiring",
                    false,
                    Some(now + Duration::days(8)),
                )],
            ),
            resource(
                "potential-boundary",
                "Potential boundary",
                OwnershipStatus::Potential,
                ReadinessState::Unavailable,
                vec![allowance(
                    "a-potential-boundary",
                    false,
                    Some(now + Duration::days(7)),
                )],
            ),
            resource(
                "potential-past",
                "Potential past",
                OwnershipStatus::Potential,
                ReadinessState::Unavailable,
                vec![allowance(
                    "a-potential-past",
                    false,
                    Some(now - Duration::days(1)),
                )],
            ),
            resource(
                "potential-outside",
                "Potential outside",
                OwnershipStatus::Potential,
                ReadinessState::Unavailable,
                vec![allowance(
                    "a-potential-outside",
                    false,
                    Some(now + Duration::days(7) + Duration::seconds(1)),
                )],
            ),
        ];
        let todos = [
            todo(
                "todo-today",
                None,
                "Due today",
                TodoStatus::Todo,
                Some(date!(2026 - 12 - 09)),
            ),
            todo(
                "todo-yesterday",
                None,
                "Overdue",
                TodoStatus::InProgress,
                Some(date!(2026 - 12 - 08)),
            ),
            todo(
                "todo-tomorrow",
                None,
                "Tomorrow",
                TodoStatus::Todo,
                Some(date!(2026 - 12 - 10)),
            ),
            todo(
                "todo-done",
                None,
                "Done",
                TodoStatus::Done,
                Some(date!(2026 - 12 - 09)),
            ),
        ];
        let milestones = [
            milestone(
                "milestone-boundary",
                "project-a",
                "Boundary milestone",
                MilestoneStatus::Upcoming,
                Some(date!(2026 - 12 - 16)),
            ),
            milestone(
                "milestone-today",
                "project-a",
                "Today milestone",
                MilestoneStatus::Upcoming,
                Some(date!(2026 - 12 - 09)),
            ),
        ];

        let items = derive(now, &projects, &resources, &todos, &milestones, &[], &[]);
        assert_eq!(
            items
                .iter()
                .filter(|item| item.kind == OverviewAttentionKind::ResourceExpiring)
                .count(),
            1
        );
        assert!(items.iter().any(|item| item.id == "owned-expiring"
            && item.resource_id.as_deref() == Some("owned-expiring")));
        assert!(!items.iter().any(|item| item.id == "owned-not-expiring"));
        assert!(items.iter().any(|item| item.id == "a-potential-boundary"));
        assert!(items.iter().any(|item| item.id == "a-potential-past"));
        assert!(!items.iter().any(|item| item.id == "a-potential-outside"));
        assert!(items.iter().any(|item| item.id == "todo-today"));
        assert!(items.iter().any(|item| item.id == "todo-yesterday"));
        assert!(!items.iter().any(|item| item.id == "todo-tomorrow"));
        assert!(!items.iter().any(|item| item.id == "todo-done"));
        assert!(items.iter().any(|item| item.id == "milestone-boundary"));
        assert!(items.iter().any(|item| item.id == "milestone-today"));
    }

    #[test]
    fn unknown_dates_and_archived_or_finished_records_are_never_fabricated() {
        let now = datetime!(2026-12-09 12:00:00 UTC);
        let projects = [
            project("active", "Active", ProjectStatus::Active),
            project("archived-project", "Archived", ProjectStatus::Archived),
        ];
        let resources = [
            resource(
                "archived-resource",
                "Archived resource",
                OwnershipStatus::Archived,
                ReadinessState::Unavailable,
                vec![allowance("archived-allowance", true, Some(now))],
            ),
            resource(
                "owned-unknown-date",
                "Owned unknown date",
                OwnershipStatus::Owned,
                ReadinessState::Unknown,
                vec![allowance("unknown-date", true, None)],
            ),
            resource(
                "potential-unknown-date",
                "Potential unknown date",
                OwnershipStatus::Potential,
                ReadinessState::Unavailable,
                vec![allowance("potential-unknown-date", false, None)],
            ),
        ];
        let todos = [
            todo("undated-todo", None, "Undated", TodoStatus::Todo, None),
            todo(
                "archived-project-todo",
                Some("archived-project"),
                "Archived project todo",
                TodoStatus::Todo,
                Some(date!(2026 - 12 - 09)),
            ),
        ];
        let milestones = [
            milestone(
                "undated-milestone",
                "active",
                "Undated milestone",
                MilestoneStatus::Upcoming,
                None,
            ),
            milestone(
                "completed-milestone",
                "active",
                "Completed milestone",
                MilestoneStatus::Completed,
                Some(date!(2026 - 12 - 09)),
            ),
            milestone(
                "cancelled-milestone",
                "active",
                "Cancelled milestone",
                MilestoneStatus::Cancelled,
                Some(date!(2026 - 12 - 09)),
            ),
            milestone(
                "archived-project-milestone",
                "archived-project",
                "Archived project milestone",
                MilestoneStatus::Upcoming,
                Some(date!(2026 - 12 - 09)),
            ),
        ];
        let items = derive(
            now,
            &projects,
            &resources,
            &todos,
            &milestones,
            &[sync_operation(
                "archived-project",
                SyncState::RecoveryRequired,
            )],
            &[conflict("archived-project", 3)],
        );
        assert!(items.is_empty(), "{items:?}");
    }

    #[test]
    fn owned_expiring_and_project_errors_group_once_with_exact_counts() {
        let now = datetime!(2026-12-09 12:00:00 UTC);
        let projects = [active_project()];
        let resources = [resource(
            "owned-grouped",
            "Owned grouped",
            OwnershipStatus::Owned,
            OWNED,
            vec![
                allowance("a1", true, Some(now + Duration::days(3))),
                allowance("a2", true, Some(now + Duration::days(2))),
                allowance("a3", true, Some(now + Duration::days(1))),
            ],
        )];
        let sync_operations = [
            sync_operation("project-a", SyncState::RecoveryRequired),
            sync_operation("project-a", SyncState::RecoveryRequired),
            sync_operation("project-a", SyncState::Prepared),
            sync_operation("project-a", SyncState::Staged),
        ];
        let conflicts = [conflict("project-a", 2), conflict("project-a", 3)];
        let items = derive(
            now,
            &projects,
            &resources,
            &[],
            &[],
            &sync_operations,
            &conflicts,
        );
        assert_eq!(
            items
                .iter()
                .filter(|item| item.kind == OverviewAttentionKind::ResourceExpiring)
                .count(),
            1
        );
        let expiring = items
            .iter()
            .find(|item| item.kind == OverviewAttentionKind::ResourceExpiring)
            .expect("expiring resource item");
        assert_eq!(expiring.id, "owned-grouped");
        assert_eq!(expiring.resource_id.as_deref(), Some("owned-grouped"));
        let project_errors = items
            .iter()
            .filter(|item| item.project_id.as_deref() == Some("project-a"))
            .collect::<Vec<_>>();
        assert_eq!(project_errors.len(), 2);
        assert_eq!(
            project_errors
                .iter()
                .find(|item| item.kind == OverviewAttentionKind::SyncConflictsOpen)
                .and_then(|item| item.conflict_count),
            Some(5)
        );
        assert!(project_errors
            .iter()
            .any(|item| item.kind == OverviewAttentionKind::SyncRecoveryRequired));
    }

    #[test]
    fn ordering_puts_sync_first_then_oldest_dated_items_then_kind_and_id() {
        let now = datetime!(2026-12-09 12:00:00 UTC);
        let projects = [active_project()];
        let resources = [
            resource(
                "resource-claim",
                "Claim",
                OwnershipStatus::Potential,
                ReadinessState::Unavailable,
                vec![allowance("claim-a", false, Some(now + Duration::days(2)))],
            ),
            resource(
                "resource-expiring",
                "Expiring",
                OwnershipStatus::Owned,
                OWNED,
                vec![allowance("expiring-a", true, Some(now + Duration::days(2)))],
            ),
        ];
        let todos = [
            todo(
                "todo-b",
                None,
                "B",
                TodoStatus::Todo,
                Some(date!(2026 - 12 - 09)),
            ),
            todo(
                "todo-a",
                None,
                "A",
                TodoStatus::Todo,
                Some(date!(2026 - 12 - 09)),
            ),
        ];
        let milestones = [milestone(
            "milestone-later",
            "project-a",
            "Later",
            MilestoneStatus::Upcoming,
            Some(date!(2026 - 12 - 14)),
        )];
        let items = derive(
            now,
            &projects,
            &resources,
            &todos,
            &milestones,
            &[sync_operation("project-a", SyncState::RecoveryRequired)],
            &[conflict("project-a", 1)],
        );
        let kinds = items
            .iter()
            .map(|item| item.kind)
            .collect::<Vec<OverviewAttentionKind>>();
        assert_eq!(kinds[0], OverviewAttentionKind::SyncRecoveryRequired);
        assert_eq!(kinds[1], OverviewAttentionKind::SyncConflictsOpen);
        assert_eq!(kinds[2], OverviewAttentionKind::TodoDue);
        assert_eq!(kinds[3], OverviewAttentionKind::TodoDue);
        assert_eq!(kinds[4], OverviewAttentionKind::ResourceExpiring);
        assert_eq!(kinds[5], OverviewAttentionKind::ResourceClaimDeadline);
        assert_eq!(kinds[6], OverviewAttentionKind::MilestoneUpcoming);
        assert_eq!(items[2].id, "todo-a");
        assert_eq!(items[3].id, "todo-b");
    }

    #[test]
    fn date_boundaries_cross_month_year_and_leap_day() {
        let now = datetime!(2026-12-28 12:00:00 UTC);
        let projects = [active_project()];
        let milestones = [milestone(
            "new-year",
            "project-a",
            "New year",
            MilestoneStatus::Upcoming,
            Some(date!(2027 - 01 - 04)),
        )];
        let items = derive(now, &projects, &[], &[], &milestones, &[], &[]);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].target_date.as_deref(), Some("2027-01-04"));

        let leap_now = datetime!(2024-02-26 12:00:00 UTC);
        let leap_milestones = [milestone(
            "leap-window",
            "project-a",
            "Leap window",
            MilestoneStatus::Upcoming,
            Some(date!(2024 - 03 - 04)),
        )];
        let items = derive(leap_now, &projects, &[], &[], &leap_milestones, &[], &[]);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].target_date.as_deref(), Some("2024-03-04"));
    }
}
