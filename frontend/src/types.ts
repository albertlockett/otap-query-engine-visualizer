// Mirrors the Rust `Trace` model serialized by expr-visualizer-core.

export type Signal = 'logs' | 'metrics' | 'traces'

export interface Trace {
  query: string
  signal: string
  root: TraceNode
}

export interface TraceNode {
  id: string
  kind: string
  scope?: string
  eval?: LeafDetail
  children: TraceNode[]
  runtime?: RuntimeResult
}

export interface LeafDetail {
  kind: string
  logicalExpr?: string
  shortCircuit?: string
  alignChildrenToRecord?: boolean
}

export interface RuntimeResult {
  resultKind: string
  valuePreview: string
  rowCount?: number
  passCount?: number
  idMask?: IdMaskSummary
}

export interface IdMaskSummary {
  variant: string
  ids?: number[]
}

export interface TraceResponse {
  trace: Trace | null
  error: string | null
}
