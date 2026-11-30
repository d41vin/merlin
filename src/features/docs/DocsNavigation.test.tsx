import { describe, expect, it } from "vitest"

import { buildDocsTree, type DocsFileSummary } from "@/docs/model"
import {
  docsRowIdForPath,
  flattenDocsRows,
  mergeExpandedFolders,
} from "@/docs/navigation"

function file(relativePath: string): DocsFileSummary {
  return {
    relativePath,
    kind: "markdown",
    sizeBytes: 10,
    modifiedAt: "2026-12-01T00:00:00Z",
    fileIdentity: null,
    contentHash: "a".repeat(64),
    encoding: "utf-8",
    features: [],
    status: "present",
    lastSeenAt: "2026-12-01T00:00:00Z",
  }
}

describe("docs navigation selectors", () => {
  it("flattens folders first and only includes expanded children", () => {
    const tree = buildDocsTree([file("guides/guide.md")], ["empty"])
    const collapsed = flattenDocsRows(tree, new Set())
    expect(collapsed.map((row) => row.name)).toEqual(["empty", "guides"])
    expect(collapsed.map((row) => row.level)).toEqual([1, 1])

    const expanded = flattenDocsRows(tree, new Set(["guides"]))
    expect(expanded.map((row) => row.name)).toEqual(["empty", "guides", "guide.md"])
    expect(expanded[2]?.level).toBe(2)
    expect(expanded[2]?.id).toBe(docsRowIdForPath("guides/guide.md"))
  })

  it("merges folder paths without collapsing existing expansion", () => {
    const merged = mergeExpandedFolders(new Set(["keep"]), [file("guides/guide.md")], ["empty"])
    expect([...merged].sort()).toEqual(["empty", "guides", "keep"])
  })
})
