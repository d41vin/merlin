import type { ProjectStatus, ProjectSummary } from "@/projects/model"

export type ProjectListFilter = "current" | ProjectStatus

export const PROJECT_LIST_FILTERS: ProjectListFilter[] = [
  "current",
  "planned",
  "active",
  "passive",
  "archived",
]

export const PROJECT_LIST_FILTER_LABELS: Record<ProjectListFilter, string> = {
  current: "Current (not archived)",
  planned: "Planned",
  active: "Active",
  passive: "Passive",
  archived: "Archived",
}

export function matchesProjectQuery(project: ProjectSummary, query: string): boolean {
  const normalized = query.trim().toLowerCase()
  if (!normalized) {
    return true
  }
  const searchable = [
    project.name,
    project.description,
    project.repository?.path ?? "",
    project.repository?.remoteIdentity ?? "",
  ]
  return searchable.some((value) => value.toLowerCase().includes(normalized))
}

export function filterProjects(
  projects: ProjectSummary[],
  query: string,
  filter: ProjectListFilter,
): ProjectSummary[] {
  return projects.filter((project) => {
    const statusMatches =
      filter === "current" ? project.status !== "archived" : project.status === filter
    return statusMatches && matchesProjectQuery(project, query)
  })
}

export function repositoryStateLabel(project: ProjectSummary): string {
  if (!project.repository) {
    return "No repository"
  }
  return project.repository.available ? "Available" : "Unavailable"
}

export function nextMilestoneLabel(project: ProjectSummary): string {
  const milestone = project.nextMilestone
  if (!milestone) {
    return "None upcoming"
  }
  const title = milestone.title.trim() || "Untitled milestone"
  return milestone.targetDate ? `${title} · ${milestone.targetDate}` : title
}
