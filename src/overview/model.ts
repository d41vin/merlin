export interface OverviewSummary {
  activeProjectCount: number
  resourceCount: number
  attentionCount: number
}

export interface OverviewSnapshot {
  summary: OverviewSummary
}
