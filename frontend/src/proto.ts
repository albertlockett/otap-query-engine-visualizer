// Client-side OTLP encoding, ported from the query-engine playground.
//
// The backend serves the OTel .proto files under /proto. protobuf.js loads them, resolves
// imports, and builds the message types we use to encode user-authored OTLP/JSON into protobuf
// bytes before sending them to the backend.

import protobuf from 'protobufjs'

import type { Signal } from './types'

let logsData: protobuf.Type | null = null
let tracesData: protobuf.Type | null = null
let metricsData: protobuf.Type | null = null

let loadPromise: Promise<void> | null = null

/** Loads the proto definitions once and builds the three top-level message types. */
export function loadProtos(): Promise<void> {
  if (loadPromise) return loadPromise

  loadPromise = new Promise((resolve, reject) => {
    const root = new protobuf.Root()
    root.resolvePath = (_origin, target) => `/proto/${target}`
    root.load(
      [
        'opentelemetry/proto/logs/v1/logs.proto',
        'opentelemetry/proto/trace/v1/trace.proto',
        'opentelemetry/proto/metrics/v1/metrics.proto',
      ],
      (err) => {
        if (err) {
          reject(err)
          return
        }
        logsData = root.lookupType('opentelemetry.proto.logs.v1.LogsData')
        tracesData = root.lookupType('opentelemetry.proto.trace.v1.TracesData')
        metricsData = root.lookupType('opentelemetry.proto.metrics.v1.MetricsData')
        resolve()
      },
    )
  })
  return loadPromise
}

function typeFor(signal: Signal): protobuf.Type {
  const t = signal === 'logs' ? logsData : signal === 'traces' ? tracesData : metricsData
  if (!t) throw new Error('proto definitions are not loaded yet')
  return t
}

/**
 * Encodes OTLP JSON into protobuf bytes.
 *
 * `fromObject` handles the string-to-Long conversion for uint64 fields that the OTLP JSON spec
 * encodes as strings, so no `verify` step is needed.
 */
export function encodeOtlp(signal: Signal, json: unknown): Uint8Array {
  const t = typeFor(signal)
  return t.encode(t.fromObject(json as Record<string, unknown>)).finish()
}

/** Base64-encodes bytes for the request body. */
export function bytesToBase64(bytes: Uint8Array): string {
  let bin = ''
  for (let i = 0; i < bytes.length; i++) bin += String.fromCharCode(bytes[i])
  return btoa(bin)
}
