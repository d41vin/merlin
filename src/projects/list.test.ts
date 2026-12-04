import { describe, expect, it } from "vitest"

import {
  filterProjects,
  matchesProjectQuery,
  nextMilestoneLabel,
  repositoryStateLabel,
} from "@/projects/list"
import type { ProjectSummary } from "@/projects/model"

function project(overrides: Partial<ProjectSummary> = {}): ProjectSummary {
  const id = overrides.id ?? "11111111-1111-4111-8111-111111111111"
  return {
    id,
    name: "Merlin",
    description: "A project",
    status: "planned",
    createdAt: "2026-11-28T00:00:00Z",
    updatedAt: "2026-11-28T00:00:00Z",
    archivedAt: null,
    archiveReason: null,
    statusBeforeArchive: null,
    chatgptProjectUrl: null,
    repository: null,
    docsRoot: null,
    nextMilestone: null,
    projectStorePath: `C:/data/project-store/${id}`,
    projectStoreReady: true,
    resourcesAllocated: 0,
    ...overrides,
  }
}

describe("project list predicates", () => {
  it("excludes archived projects from the default view", () => {
    const projects = [
      project({ id: "11111111-1111-4111-8111-111111111111", name: "Planned" }),
      project({ id: "22222222-2222-4222-8222-222222222222", name: "Active", status: "active" }),
      project({ id: "33333333-3333-4333-8333-333333333333", name: "Passive", status: "passive" }),
      project({ id: "44444444-4444-4444-8444-444444444444", name: "Archived", status: "archived" }),
    ]

    expect(filterProjects(projects, "", "current").map((entry) => entry.name)).toEqual([
      "Planned",
      "Active",
      "Passive",
    ])
  })

  it("filters explicit statuses including archived", () => {
    const projects = [
      project({ id: "11111111-1111-4111-8111-111111111111", name: "Planned" }),
      project({ id: "22222222-2222-4222-8222-222222222222", name: "Active", status: "active" }),
      project({ id: "33333333-3333-4333-8333-333333333333", name: "Passive", status: "passive" }),
      project({
        id: "44444444-4444-4444-8444-444444444444",
        name: "Archived",
        status: "archived",
      }),
    ]

    expect(filterProjects(projects, "", "planned").map((entry) => entry.name)).toEqual(["Planned"])
    expect(filterProjects(projects, "", "active").map((entry) => entry.name)).toEqual(["Active"])
    expect(filterProjects(projects, "", "passive").map((entry) => entry.name)).toEqual(["Passive"])
    expect(filterProjects(projects, "", "archived").map((entry) => entry.name)).toEqual([
      "Archived",
    ])
  })

  it("searches names, descriptions, and repository metadata case-insensitively", () => {
    const projects = [
      project({
        id: "11111111-1111-4111-8111-111111111111",
        name: "Apollo",
        description: "Lunar landing",
      }),
      project({
        id: "22222222-2222-4222-8222-222222222222",
        name: "Merlin",
        description: "Local-first desktop",
        repository: {
          path: "C:/dev/grail",
          remoteIdentity: "https://example.com/round/table.git",
          defaultBranch: null,
          connectionStatus: "connected",
          available: true,
        },
      }),
    ]

    expect(matchesProjectQuery(projects[0], "apollo")).toBe(true)
    expect(matchesProjectQuery(projects[0], "lunar")).toBe(true)
    expect(matchesProjectQuery(projects[1], "GRAIL")).toBe(true)
    expect(matchesProjectQuery(projects[1], "round/table")).toBe(true)
    expect(matchesProjectQuery(projects[1], "missing")).toBe(false)
    expect(matchesProjectQuery(projects[1], "   ")).toBe(true)
  })

  it("keeps archived projects searchable only through the archived filter", () => {
    const archived = project({
      id: "44444444-4444-4444-8444-444444444444",
      name: "Old Apollo",
      status: "archived",
    })

    expect(filterProjects([archived], "Apollo", "current")).toEqual([])
    expect(filterProjects([archived], "Apollo", "archived")).toEqual([archived])
  })

  it("reports repository states honestly", () => {
    expect(repositoryStateLabel(project())).toBe("No repository")
    expect(
      repositoryStateLabel(
        project({
          repository: {
            path: "C:/dev/unavailable",
            remoteIdentity: null,
            defaultBranch: null,
            connectionStatus: "unavailable",
            available: false,
          },
        }),
      ),
    ).toBe("Unavailable")
  })

  it("shows only the derived next milestone or an honest empty label", () => {
    expect(nextMilestoneLabel(project())).toBe("None upcoming")
    expect(
      nextMilestoneLabel(
        project({
          nextMilestone: {
            id: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
            title: "Launch",
            targetDate: "2026-12-15",
          },
        }),
      ),
    ).toBe("Launch · 2026-12-15")
    expect(
      nextMilestoneLabel(
        project({
          nextMilestone: {
            id: "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
            title: "   ",
            targetDate: null,
          },
        }),
      ),
    ).toBe("Untitled milestone")
  })
})
