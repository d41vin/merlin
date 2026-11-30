import { resolve } from "node:path"

import { describe, expect, it } from "vitest"

import {
  buildReport,
  computeContextUsage,
  decideExitCode,
  findLatestCompaction,
  findModelLimit,
  formatHumanReport,
  parseArgs,
  parseMessagesResponse,
  selectLastAssistant,
  StatusError,
  validateDirectory,
} from "./session-status.mjs"

const MODEL = {
  id: "deepseek-v4.1-flash-1017-free",
  providerID: "tokenrouter",
  modelID: "deepseek/deepseek-v4.1-flash-1017-free",
  limit: { context: 10_000, output: 4_000 },
  settings: { apiKey: "must-not-be-returned" },
}

const MODEL_REF = {
  id: "deepseek-v4.1-flash-1017-free",
  providerID: "tokenrouter",
  variant: "max",
}

function assistant(overrides = {}) {
  return {
    id: "msg_1",
    type: "assistant",
    model: MODEL_REF,
    time: { created: 1_000, completed: 1_100 },
    tokens: { input: 1_000, output: 300, reasoning: 200, cache: { read: 2_000, write: 500 } },
    ...overrides,
  }
}

describe("session status arguments", () => {
  it("reads the session and directory from the environment with a 60% default", () => {
    const args = parseArgs([], {
      OPENCODE_SESSION_ID: "ses_abc123",
      MERLIN_WORKFLOW_DIRECTORY: "C:/dev/merlin",
    })
    expect(args.sessionID).toBe("ses_abc123")
    expect(args.directory).toBe(resolve("C:/dev/merlin"))
    expect(args.threshold).toBe(60)
    expect(args.json).toBe(false)
  })

  it("accepts explicit flags and a threshold override", () => {
    const args = parseArgs([
      "--session",
      "ses_abc123",
      "--threshold",
      "55",
      "--limit",
      "9000",
      "--json",
    ])
    expect(args.sessionID).toBe("ses_abc123")
    expect(args.threshold).toBe(55)
    expect(args.modelLimit).toBe(9000)
    expect(args.json).toBe(true)
  })

  it("rejects malformed thresholds, limits, and unknown arguments", () => {
    expect(() => parseArgs(["--threshold", "0"])).toThrow(StatusError)
    expect(() => parseArgs(["--threshold", "101"])).toThrow(StatusError)
    expect(() => parseArgs(["--limit", "1.5"])).toThrow(StatusError)
    expect(() => parseArgs(["--limit", "0"])).toThrow(StatusError)
    expect(() => parseArgs(["--nope"])).toThrow(/Unknown argument/)
  })

  it("rejects directory and argument injection characters", () => {
    expect(validateDirectory("C:\\dev\\merlin")).toBe("C:\\dev\\merlin")
    expect(() => validateDirectory("C:\\dev\\%TEMP%")).toThrow(StatusError)
    expect(() => validateDirectory('C:\\dev\\a"b')).toThrow(StatusError)
    expect(() => validateDirectory("C:\\dev\\a\nb")).toThrow(StatusError)
  })
})

describe("session message selection", () => {
  it("returns messages sorted newest first and rejects unexpected shapes", () => {
    const messages = parseMessagesResponse({
      data: [{ id: "old", time: { created: 10 } }, { id: "new", time: { created: 20 } }, null],
    })
    expect(messages.map((message) => message.id)).toEqual(["new", "old"])
    expect(() => parseMessagesResponse({ data: "nope" })).toThrow(/unexpected shape/)
    expect(() => parseMessagesResponse(null)).toThrow(/unexpected shape/)
  })

  it("selects the newest assistant message that has token usage", () => {
    const selected = selectLastAssistant([
      assistant({ id: "older", time: { created: 10, completed: 20 } }),
      assistant({ id: "newer", time: { created: 30, completed: 40 } }),
      { id: "pending", type: "assistant", time: { created: 50 } },
      { id: "user", type: "user", time: { created: 60 } },
    ])
    expect(selected.message.id).toBe("newer")
    expect(selected.stale).toBe(false)
  })

  it("marks an unfinished assistant message as a lower bound", () => {
    const selected = selectLastAssistant([
      assistant({ time: { created: 10, completed: undefined } }),
    ])
    expect(selected.stale).toBe(true)
  })

  it("returns null when no assistant token usage exists", () => {
    expect(selectLastAssistant([{ id: "user", type: "user" }])).toBeNull()
  })

  it("finds the newest compaction record", () => {
    const compaction = findLatestCompaction([
      { id: "a", type: "compaction", time: { created: 10 }, status: "completed" },
      { id: "b", type: "compaction", time: { created: 20 }, status: "completed" },
      { id: "c", type: "assistant", time: { created: 30 } },
    ])
    expect(compaction.id).toBe("b")
    expect(compaction.completed).toBe(true)
    expect(findLatestCompaction([])).toBeNull()
  })
})

describe("model limits", () => {
  it("matches the assistant model by provider and id without exposing settings", () => {
    const limit = findModelLimit([MODEL], MODEL_REF)
    expect(limit).toEqual({
      model: "deepseek-v4.1-flash-1017-free",
      providerID: "tokenrouter",
      context: 10_000,
      input: null,
    })
    expect(Object.keys(limit)).not.toContain("settings")
    expect(JSON.stringify(limit)).not.toContain("must-not-be-returned")
  })

  it("matches a provider-qualified modelID suffix", () => {
    const limit = findModelLimit(
      [
        {
          id: "display-name",
          providerID: "tokenrouter",
          modelID: "vendor/model",
          limit: { context: 5_000 },
        },
      ],
      { id: "model", providerID: "tokenrouter" },
    )
    expect(limit.context).toBe(5_000)
  })

  it("fails closed for another provider or an unknown model", () => {
    expect(findModelLimit([MODEL], { id: MODEL.id, providerID: "other" })).toBeNull()
    expect(findModelLimit([MODEL], { id: "unknown", providerID: "tokenrouter" })).toBeNull()
    expect(findModelLimit([{ ...MODEL, limit: undefined }], MODEL_REF)).toBeNull()
    expect(findModelLimit(null, MODEL_REF)).toBeNull()
  })
})

describe("context arithmetic", () => {
  it("sums input, cache, output, and reasoning tokens", () => {
    const usage = computeContextUsage({
      tokens: assistant().tokens,
      limit: { context: 10_000 },
      threshold: 60,
    })
    expect(usage.used).toBe(4_000)
    expect(usage.percent).toBe(40)
    expect(usage.thresholdTokens).toBe(6_000)
    expect(usage.handoffRequired).toBe(false)
    expect(usage.headroom).toBe(2_000)
    expect(usage.remaining).toBe(6_000)
  })

  it("requires a handoff exactly at the threshold boundary", () => {
    const usage = computeContextUsage({
      tokens: { input: 6_000 },
      limit: { context: 10_000 },
      threshold: 60,
    })
    expect(usage.used).toBe(6_000)
    expect(usage.handoffRequired).toBe(true)
    expect(usage.headroom).toBe(0)
  })

  it("uses the smaller of the context and input limits", () => {
    const usage = computeContextUsage({
      tokens: { input: 500 },
      limit: { context: 10_000, input: 1_000 },
      threshold: 60,
    })
    expect(usage.effectiveLimit).toBe(1_000)
    expect(usage.percent).toBe(50)
    expect(usage.handoffRequired).toBe(false)
  })

  it("fails closed when the limit is unknown", () => {
    const usage = computeContextUsage({
      tokens: { input: 500 },
      limit: null,
      threshold: 60,
    })
    expect(usage.ok).toBe(false)
    expect(usage.handoffRequired).toBe(true)
    expect(usage.percent).toBeNull()
    expect(usage.thresholdTokens).toBeNull()
  })

  it("ignores negative and non-numeric token counts", () => {
    const usage = computeContextUsage({
      tokens: { input: 100, output: -5, reasoning: Number.NaN, cache: { read: 50 } },
      limit: { context: 10_000 },
    })
    expect(usage.used).toBe(150)
  })
})

describe("report decisions", () => {
  const baseline = {
    sessionID: "ses_abc123",
    messages: [assistant()],
    models: [MODEL],
    threshold: 60,
  }

  it("continues below the threshold with no compaction", () => {
    const report = buildReport(baseline)
    expect(report.ok).toBe(true)
    expect(report.handoffRequired).toBe(false)
    expect(decideExitCode(report)).toBe(0)
    expect(formatHumanReport(report)).toContain("-> CONTINUE")
  })

  it("hands off at the threshold", () => {
    const report = buildReport({
      ...baseline,
      messages: [assistant({ tokens: { input: 6_000 } })],
    })
    expect(report.handoffRequired).toBe(true)
    expect(decideExitCode(report)).toBe(2)
    expect(formatHumanReport(report)).toContain("-> HANDOFF")
  })

  it("hands off after any compaction even when the count is low", () => {
    const report = buildReport({
      ...baseline,
      compactions: [
        {
          id: "c",
          type: "compaction",
          time: { created: 900 },
          status: "completed",
          reason: "auto",
        },
      ],
    })
    expect(report.used).toBe(4_000)
    expect(report.compactionForcesHandoff).toBe(true)
    expect(report.handoffRequired).toBe(true)
  })

  it("fails closed and exits 2 when the model limit is unknown", () => {
    const report = buildReport({ ...baseline, models: [] })
    expect(report.ok).toBe(false)
    expect(report.handoffRequired).toBe(true)
    expect(decideExitCode(report)).toBe(2)
    expect(formatHumanReport(report)).toContain("MERLIN CONTEXT: UNKNOWN")
  })

  it("refuses to guess when no assistant usage exists", () => {
    expect(() => buildReport({ ...baseline, messages: [] })).toThrow(/No assistant token usage/)
  })

  it("warns about a completed compaction in the human report", () => {
    const report = buildReport({
      ...baseline,
      compactions: [
        {
          id: "c",
          type: "compaction",
          time: { created: 900 },
          status: "completed",
          reason: "auto",
        },
      ],
    })
    expect(formatHumanReport(report)).toMatch(/compaction recorded.*hand off now/s)
  })
})
