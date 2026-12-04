// Calls the backend trace endpoint.

import { bytesToBase64, encodeOtlp } from './proto'
import type { Signal, TraceResponse } from './types'

/** Encodes the batch, POSTs the query, and returns the trace response. */
export async function requestTrace(
  query: string,
  signal: Signal,
  data: unknown,
): Promise<TraceResponse> {
  const bytes = encodeOtlp(signal, data)
  const resp = await fetch('/api/trace', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      query,
      signal_type: signal,
      data: bytesToBase64(bytes),
    }),
  })
  return (await resp.json()) as TraceResponse
}
