import { useEffect, useState } from 'react'

import './App.css'
import { requestTrace } from './api'
import { loadProtos } from './proto'
import { SAMPLES } from './samples'
import { TraceTree } from './TraceTree'
import type { Signal, Trace } from './types'

const SIGNALS: Signal[] = ['logs', 'metrics', 'traces']

export default function App() {
  const [signal, setSignal] = useState<Signal>('logs')
  const [query, setQuery] = useState(SAMPLES.logs.query)
  const [dataText, setDataText] = useState(JSON.stringify(SAMPLES.logs.data, null, 2))
  const [trace, setTrace] = useState<Trace | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)
  const [protosReady, setProtosReady] = useState(false)

  useEffect(() => {
    loadProtos().then(
      () => setProtosReady(true),
      (e) => setError(`failed to load proto definitions: ${e.message}`),
    )
  }, [])

  function loadSample(next: Signal) {
    setSignal(next)
    setQuery(SAMPLES[next].query)
    setDataText(JSON.stringify(SAMPLES[next].data, null, 2))
    setTrace(null)
    setError(null)
  }

  async function run() {
    setError(null)
    setBusy(true)
    try {
      const data = JSON.parse(dataText)
      const resp = await requestTrace(query, signal, data)
      if (resp.error) {
        setError(resp.error)
        setTrace(null)
      } else {
        setTrace(resp.trace)
      }
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e))
      setTrace(null)
    } finally {
      setBusy(false)
    }
  }

  return (
    <div className="app">
      <header>
        <h1>Expression Visualizer</h1>
        <p>Plan an OPL expression and watch each node evaluate against a sample batch.</p>
      </header>

      <div className="controls">
        <label>
          Signal
          <select value={signal} onChange={(e) => loadSample(e.target.value as Signal)}>
            {SIGNALS.map((s) => (
              <option key={s} value={s}>
                {s}
              </option>
            ))}
          </select>
        </label>

        <label className="query">
          Expression
          <input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="severity_number > 9"
            spellCheck={false}
          />
        </label>

        <button onClick={run} disabled={busy || !protosReady}>
          {busy ? 'Tracing...' : protosReady ? 'Trace' : 'Loading protos...'}
        </button>
      </div>

      <div className="panes">
        <section className="editor">
          <h2>Sample batch (OTLP JSON)</h2>
          <textarea
            value={dataText}
            onChange={(e) => setDataText(e.target.value)}
            spellCheck={false}
          />
        </section>

        <section className="result">
          <h2>Expression trace</h2>
          {error && <pre className="error">{error}</pre>}
          {!error && trace && <TraceTree root={trace.root} />}
          {!error && !trace && <p className="hint">Trace an expression to see its tree.</p>}
        </section>
      </div>
    </div>
  )
}
