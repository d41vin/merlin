import { readFileSync } from "node:fs"

import { describe, expect, it } from "vitest"

function stylesheet(path) {
  return readFileSync(path, "utf8")
}

describe("workbench motion contract", () => {
  it("inherits the shared reduced-motion guard without adding workbench animation", () => {
    const base = stylesheet("src/styles/base.css")
    expect(base).toContain("@media (prefers-reduced-motion: reduce)")
    expect(base).toContain('data-force-reduced-motion="true"')

    const components = stylesheet("src/styles/components.css")
    const start = components.indexOf(".merlin-project-workspace")
    expect(start).toBeGreaterThanOrEqual(0)
    const responsive = components.indexOf("@media (max-width: 900px)", start)
    const workbench = components.slice(start, responsive === -1 ? undefined : responsive)
    expect(workbench).not.toMatch(/\b(?:transition|animation)\s*:/)
  })
})
