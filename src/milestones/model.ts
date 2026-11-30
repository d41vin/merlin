export type MilestoneStatus = "upcoming" | "completed" | "cancelled"

export interface MilestoneSummary {
  id: string
  projectId: string
  title: string
  description: string
  targetDate: string | null
  status: MilestoneStatus
  createdAt: string
  updatedAt: string
}

export const MILESTONE_STATUS_LABELS: Record<MilestoneStatus, string> = {
  upcoming: "Upcoming",
  completed: "Completed",
  cancelled: "Cancelled",
}

export const MILESTONE_STATUS_ORDER: MilestoneStatus[] = ["upcoming", "completed", "cancelled"]

export interface MilestoneGroup {
  status: MilestoneStatus
  label: string
  milestones: MilestoneSummary[]
}

export function milestoneDisplayTitle(milestone: { title: string }): string {
  const title = milestone.title.trim()
  return title || "Untitled milestone"
}

export function milestoneTargetLabel(milestone: { targetDate: string | null }): string {
  return milestone.targetDate ? `Target ${milestone.targetDate}` : "No target date"
}

function compareMilestones(left: MilestoneSummary, right: MilestoneSummary): number {
  const leftDate = left.targetDate ?? ""
  const rightDate = right.targetDate ?? ""
  if (leftDate !== rightDate) {
    if (!leftDate) return 1
    if (!rightDate) return -1
    return leftDate < rightDate ? -1 : 1
  }
  if (left.createdAt !== right.createdAt) {
    return left.createdAt < right.createdAt ? -1 : 1
  }
  return left.id < right.id ? -1 : left.id > right.id ? 1 : 0
}

export function groupMilestones(milestones: MilestoneSummary[]): MilestoneGroup[] {
  const sorted = [...milestones].sort(compareMilestones)
  return MILESTONE_STATUS_ORDER.map((status) => ({
    status,
    label: MILESTONE_STATUS_LABELS[status],
    milestones: sorted.filter((milestone) => milestone.status === status),
  }))
}
