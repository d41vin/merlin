#!/usr/bin/env node

/**
 * Read-only context-usage check for an OpenCode session.
 *
 * OpenCode does not expose a direct "percent of context used" endpoint. The
 * current occupancy is derived from the newest assistant message's token usage
 * and the model's effective context limit. The helper fails closed: an unknown
 * session, model, or limit is never treated as safe.
 *
 * Run it from the session being checked so OPENCODE_SESSION_ID is inherited:
 *
 *   node scripts/session-status.mjs
 *   node scripts/session-status.mjs --json
 *   node scripts/session-status.mjs --threshold 60
 *
 * The model list response contains provider settings, including credentials.
 * It is parsed in memory only; this helper never prints or persists the raw
 * response.
 */

import { spawnSync } from "node:child_process"
import { resolve } from "node:path"
import { pathToFileURL } from "node:url"

const DEFAULT_THRESHOLD = 60
const ASSISTANT_MESSAGE_LIMIT = 20
const COMPACTION_MESSAGE_LIMIT = 5
const MAX_BUFFER = 32 * 1024 * 1024
const SESSION_ID_PATTERN = /^ses_[A-Za-z0-9]+$/

export class StatusError extends Error {
  constructor(message, exitCode = 1) {
    super(message)
    this.name = "StatusError"
    this.exitCode = exitCode
  }
}

export function parseArgs(argv, env = process.env) {
  const args = {
    sessionID: env.OPENCODE_SESSION_ID ?? "",
    directory: resolve(env.MERLIN_WORKFLOW_DIRECTORY ?? "."),
    threshold: DEFAULT_THRESHOLD,
    modelLimit: null,
    json: false,
    help: false,
  }

  for (let index = 0; index < argv.length; index += 1) {
    const argument = argv[index]
    if (argument === "--session") {
      args.sessionID = argv[++index] ?? ""
    } else if (argument === "--directory") {
      args.directory = resolve(argv[++index] ?? ".")
    } else if (argument === "--threshold") {
      args.threshold = Number(argv[++index])
    } else if (argument === "--limit") {
      args.modelLimit = Number(argv[++index])
    } else if (argument === "--json") {
      args.json = true
    } else if (argument === "--help" || argument === "-h") {
      args.help = true
    } else {
      throw new StatusError(`Unknown argument: ${argument}`, 1)
    }
  }

  if (!Number.isFinite(args.threshold) || args.threshold <= 0 || args.threshold > 100) {
    throw new StatusError("--threshold must be greater than 0 and at most 100", 1)
  }
  if (args.modelLimit !== null && (!Number.isInteger(args.modelLimit) || args.modelLimit <= 0)) {
    throw new StatusError("--limit must be a positive integer token count", 1)
  }
  return args
}

export function validateDirectory(directory) {
  if (!directory || directory.includes("\0") || /[\r\n%"]/u.test(directory)) {
    throw new StatusError("The working directory contains an unsupported character", 1)
  }
  return directory
}

function quoteArgument(value) {
  const text = String(value)
  if (text.includes("\0") || /[\r\n%"]/u.test(text)) {
    throw new StatusError("A command argument contains an unsupported character", 1)
  }
  return `"${text}"`
}

function runOpenCodeApi(args) {
  const command = ["opencode", "api", ...args.map(quoteArgument)].join(" ")
  const result = spawnSync(command, {
    encoding: "utf8",
    maxBuffer: MAX_BUFFER,
    shell: true,
    windowsHide: true,
  })

  if (result.error) {
    throw new StatusError("Could not run the OpenCode API client", 1)
  }
  if (result.status !== 0) {
    throw new StatusError("The OpenCode API request failed", 1)
  }
  const output = String(result.stdout ?? "")
    .replace(/^\uFEFF/u, "")
    .trim()
  if (!output) throw new StatusError("The OpenCode API returned an empty response", 1)
  try {
    return JSON.parse(output)
  } catch {
    throw new StatusError("The OpenCode API returned an unreadable response", 1)
  }
}

export function requireSessionID(sessionID) {
  if (!SESSION_ID_PATTERN.test(sessionID)) {
    throw new StatusError("OPENCODE_SESSION_ID is missing or malformed", 1)
  }
  return sessionID
}

export function fetchMessages(sessionID, { type, limit }) {
  const id = requireSessionID(sessionID)
  const params = [
    "session.message.list",
    "--param",
    `sessionID=${id}`,
    "--param",
    "order=desc",
    "--param",
    `limit=${limit}`,
  ]
  if (type) params.push("--param", `type=${type}`)
  return runOpenCodeApi(params)
}

export function fetchModels(directory) {
  const safeDirectory = validateDirectory(directory)
  return runOpenCodeApi(["model.list", "--param", `location[directory]=${safeDirectory}`])
}

export function parseMessagesResponse(response) {
  if (!response || typeof response !== "object" || !Array.isArray(response.data)) {
    throw new StatusError("The session message response has an unexpected shape", 1)
  }
  return response.data
    .filter((message) => message && typeof message === "object")
    .sort((left, right) => Number(right.time?.created ?? 0) - Number(left.time?.created ?? 0))
}

export function selectLastAssistant(messages) {
  const assistantMessages = [...messages]
    .filter(
      (message) =>
        message.type === "assistant" && message.tokens && typeof message.tokens === "object",
    )
    .sort((left, right) => Number(right.time?.created ?? 0) - Number(left.time?.created ?? 0))
  if (assistantMessages.length === 0) return null
  const message = assistantMessages[0]
  return {
    message,
    stale: !message.time?.completed,
    lastAssistantAt: message.time?.created ?? null,
  }
}

export function findLatestCompaction(compactions) {
  const completed = [...compactions]
    .filter((message) => message && message.type === "compaction")
    .sort((left, right) => Number(right.time?.created ?? 0) - Number(left.time?.created ?? 0))
  if (completed.length === 0) return null
  const compaction = completed[0]
  return {
    id: compaction.id ?? null,
    at: compaction.time?.created ?? null,
    status: compaction.status ?? null,
    reason: compaction.reason ?? null,
    completed: compaction.status === "completed",
  }
}

export function findModelLimit(models, modelRef) {
  if (!Array.isArray(models) || !modelRef?.id || !modelRef?.providerID) return null
  const candidates = models.filter(
    (model) => model && typeof model === "object" && model.providerID === modelRef.providerID,
  )

  const model =
    candidates.find((candidate) => candidate.id === modelRef.id) ??
    candidates.find((candidate) => candidate.modelID === modelRef.id) ??
    candidates.find(
      (candidate) =>
        typeof candidate.modelID === "string" && candidate.modelID.endsWith(`/${modelRef.id}`),
    )
  const limit = model?.limit
  if (!limit || !Number.isFinite(limit.context) || limit.context <= 0) return null

  return {
    model: model.id ?? model.modelID,
    providerID: model.providerID,
    context: limit.context,
    input: Number.isFinite(limit.input) && limit.input > 0 ? limit.input : null,
  }
}

function readTokenCount(value) {
  return Number.isFinite(value) && value > 0 ? value : 0
}

export function computeContextUsage({ tokens, limit, threshold = DEFAULT_THRESHOLD }) {
  const usage = {
    input: readTokenCount(tokens?.input),
    cacheRead: readTokenCount(tokens?.cache?.read),
    cacheWrite: readTokenCount(tokens?.cache?.write),
    output: readTokenCount(tokens?.output),
    reasoning: readTokenCount(tokens?.reasoning),
  }
  const used = usage.input + usage.cacheRead + usage.cacheWrite + usage.output + usage.reasoning

  if (!limit || !Number.isFinite(limit.context) || limit.context <= 0) {
    return {
      ok: false,
      reason: "Model context limit is unknown",
      used,
      usage,
      limit: null,
      effectiveLimit: null,
      percent: null,
      threshold,
      thresholdTokens: null,
      handoffRequired: true,
    }
  }

  const effectiveLimit = Math.min(
    limit.context,
    Number.isFinite(limit.input) && limit.input > 0 ? limit.input : limit.context,
  )
  if (!Number.isFinite(effectiveLimit) || effectiveLimit <= 0) {
    return {
      ok: false,
      reason: "Model effective context limit is unknown",
      used,
      usage,
      limit,
      effectiveLimit: null,
      percent: null,
      threshold,
      thresholdTokens: null,
      handoffRequired: true,
    }
  }

  const percent = Math.round((used / effectiveLimit) * 1000) / 10
  const thresholdTokens = Math.floor((effectiveLimit * threshold) / 100)
  return {
    ok: true,
    reason: null,
    used,
    usage,
    limit,
    effectiveLimit,
    percent,
    threshold,
    thresholdTokens,
    handoffRequired: used >= thresholdTokens,
    headroom: Math.max(0, thresholdTokens - used),
    remaining: Math.max(0, effectiveLimit - used),
  }
}

function formatNumber(value) {
  return typeof value === "number" && Number.isFinite(value)
    ? Intl.NumberFormat("en-US").format(value)
    : "unknown"
}

function formatDate(value) {
  return typeof value === "number" && Number.isFinite(value)
    ? new Date(value).toISOString()
    : "unknown"
}

export function formatHumanReport(report) {
  if (!report.ok) {
    return [
      "MERLIN CONTEXT: UNKNOWN - fail closed and hand off/stop.",
      `Reason: ${report.reason}`,
      `Session: ${report.sessionID ?? "unknown"}`,
      report.used > 0 ? `Observed tokens: ${formatNumber(report.used)}` : null,
    ]
      .filter(Boolean)
      .join("\n")
  }

  const verdict = report.handoffRequired ? "HANDOFF" : "CONTINUE"
  const lines = [
    `MERLIN CONTEXT: ${formatNumber(report.used)} / ${formatNumber(report.effectiveLimit)} (${report.percent}%) | threshold ${report.threshold}% -> ${verdict}`,
    `Model: ${report.model?.providerID ?? "unknown"}/${report.model?.id ?? "unknown"} (limit ${formatNumber(report.effectiveLimit)})`,
    `Headroom: ${formatNumber(report.headroom)} tokens before the ${report.threshold}% handoff`,
    `Session: ${report.sessionID}`,
    `Last assistant: ${formatDate(report.lastAssistantAt)}${report.stale ? " (incomplete turn; usage is a lower bound)" : ""}`,
  ]
  if (report.compaction) {
    lines.push(
      `WARNING: compaction recorded at ${formatDate(report.compaction.at)} (${report.compaction.reason ?? "unknown reason"}); ${
        report.compaction.completed
          ? "hand off now."
          : "treat the context as unreliable and hand off."
      }`,
    )
  }
  return lines.join("\n")
}

export function buildReport({
  sessionID,
  messages,
  compactions = [],
  models,
  threshold,
  modelLimit,
}) {
  const assistant = selectLastAssistant(messages)
  if (!assistant) {
    throw new StatusError("No assistant token usage is available for this session", 2)
  }
  const compaction = findLatestCompaction(compactions)
  const limit = modelLimit ?? findModelLimit(models, assistant.message.model)
  const usage = computeContextUsage({
    tokens: assistant.message.tokens,
    limit,
    threshold,
  })
  const compactionForcesHandoff = Boolean(compaction)
  return {
    ok: usage.ok,
    reason: usage.reason,
    sessionID,
    model: {
      id: assistant.message.model?.id ?? null,
      providerID: assistant.message.model?.providerID ?? null,
      variant: assistant.message.model?.variant ?? null,
    },
    limit,
    effectiveLimit: usage.effectiveLimit,
    used: usage.used,
    usage: usage.usage,
    percent: usage.percent,
    threshold: usage.threshold,
    thresholdTokens: usage.thresholdTokens,
    headroom: usage.headroom ?? null,
    remaining: usage.remaining ?? null,
    handoffRequired: usage.handoffRequired || compactionForcesHandoff,
    compactionForcesHandoff,
    compaction,
    lastAssistantAt: assistant.lastAssistantAt,
    stale: assistant.stale,
    messagesScanned: messages.length,
  }
}

export function decideExitCode(report) {
  return report.ok && !report.handoffRequired ? 0 : 2
}

export function helpText() {
  return [
    "Usage: node scripts/session-status.mjs [options]",
    "",
    "Options:",
    "  --session <ses_...>   Session to inspect (default: OPENCODE_SESSION_ID)",
    "  --directory <path>    Workspace directory for model lookup",
    "  --threshold <percent> Handoff threshold (default: 60)",
    "  --limit <tokens>      Override the model context limit",
    "  --json                Print machine-readable JSON",
    "  --help                Show this help",
    "",
    "Exit codes: 0 = continue, 2 = hand off (threshold, compaction, or unknown limit),",
    "            1 = the check could not run.",
  ].join("\n")
}

export function main(argv = process.argv.slice(2), env = process.env) {
  const args = parseArgs(argv, env)
  if (args.help) {
    console.log(helpText())
    return 0
  }

  const messages = parseMessagesResponse(
    fetchMessages(args.sessionID, { limit: ASSISTANT_MESSAGE_LIMIT }),
  )
  const compactions = parseMessagesResponse(
    fetchMessages(args.sessionID, {
      type: "compaction",
      limit: COMPACTION_MESSAGE_LIMIT,
    }),
  )
  const models = args.modelLimit === null ? fetchModels(args.directory) : null
  const report = buildReport({
    sessionID: args.sessionID,
    messages,
    compactions,
    models: models?.data ?? [],
    threshold: args.threshold,
    modelLimit:
      args.modelLimit === null
        ? null
        : { model: "override", providerID: "override", context: args.modelLimit, input: null },
  })

  if (args.json) {
    console.log(JSON.stringify(report, null, 2))
  } else {
    console.log(formatHumanReport(report))
  }
  return decideExitCode(report)
}

const invokedPath = process.argv[1] ? pathToFileURL(resolve(process.argv[1])).href : null
if (invokedPath && import.meta.url === invokedPath) {
  try {
    process.exitCode = main()
  } catch (error) {
    const message = error instanceof Error ? error.message : "Unknown status error"
    console.error(`MERLIN CONTEXT: ERROR - ${message}`)
    process.exitCode = error instanceof StatusError ? error.exitCode : 1
  }
}
