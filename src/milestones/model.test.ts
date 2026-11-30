import { describe, expect, it } from "vitest"

import {
  groupMilestones,
  MILESTONE_STATUS_LABELS,
  milestoneDisplayTitle,
  milestoneTargetLabel,
  type MilestoneSummary,
} from "@/milestones/model"

function milestone(overrides: Partial<MilestoneSummary> = {}): MilestoneSummary {
  return {
    id: "11111111-1111-4111-8111-111111111111",
    projectId: "22222222-2222-4222-8222-222222222222",
    title: "Launch",
    description: "",
    targetDate: null,
    status: "upcoming",
    createdAt: "2026-11-28T00:00:00Z",
    updatedAt: "2026-11-28T00:00:00Z",
    ...overrides,
  }
}

describe("milestone model", () => {
  it("labels all three statuses distinctly and orders groups upcoming, completed, cancelled", () => {
    expect(MILESTONE_STATUS_LABELS).toEqual({
      upcoming: "Upcoming",
      completed: "Completed",
      cancelled: "Cancelled",
    })
    const groups = groupMilestones([
      milestone({ id: "cancelled", status: "cancelled" }),
      milestone({ id: "completed", status: "completed" }),
      milestone({ id: "upcoming", status: "upcoming" }),
    ])
    expect(groups.map((group) => group.label)).toEqual(["Upcoming", "Completed", "Cancelled"])
    expect(groups.map((group) => group.milestones[0]?.id)).toEqual([
      "upcoming",
      "completed",
      "cancelled",
    ])
  })

  it("sorts dated milestones by target date with undated last, then by creation and id", () => {
    const groups = groupMilestones([
      milestone({ id: "undated", targetDate: null }),
      milestone({ id: "later", targetDate: "2026-12-20" }),
      milestone({
        id: "tie-b",
        targetDate: "2026-12-01",
        createdAt: "2026-01-02T00:00:00Z",
      }),
      milestone({
        id: "tie-a",
        targetDate: "2026-12-01",
        createdAt: "2026-01-01T00:00:00Z",
      }),
    ])
    expect(groups[0]?.milestones.map((item) => item.id)).toEqual([
      "tie-a",
      "tie-b",
      "later",
      "undated",
    ])
  })

  it("shows an honest untitled milestone and target label for optional fields", () => {
    expect(milestoneDisplayTitle({ title: "  " })).toBe("Untitled milestone")
    expect(milestoneDisplayTitle({ title: " Launch " })).toBe("Launch")
    expect(milestoneTargetLabel({ targetDate: "2026-12-01" })).toBe("Target 2026-12-01")
    expect(milestoneTargetLabel({ targetDate: null })).toBe("No target date")
  })
})
