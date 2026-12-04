import { useEffect, useState } from 'react'

import './App.css'
import { requestTrace } from './api'
import { loadProtos } from './proto'
import { SAMPLES } from './samples'
import {
  clearHistory,
  loadHistory,
  loadSession,
  pushHistory,
  removeHistory,
  saveSession,
  type HistoryEntry,
} from './storage'
import { TraceTree } from './TraceTree'
import type { Signal, Trace } from './types'

const SIGNALS: Signal[] = ['logs', 'metrics', 'traces']

// Restore the last session so a refresh keeps your query and batch; otherwise seed from the
// logs sample.
const INITIAL = loadSession() ?? {
  signal: 'logs' as Signal,
  query: SAMPLES.logs.query,
  dataText: JSON.stringify(SAMPLES.logs.data, null, 2),
}

export default function App() {
  const [signal, setSignal] = useState<Signal>(INITIAL.signal)
  const [query, setQuery] = useState(INITIAL.query)
  const [dataText, setDataText] = useState(INITIAL.dataText)
  const [history, setHistory] = useState<HistoryEntry[]>(() => loadHistory())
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

  // Persist editor state so a refresh restores it.
  useEffect(() => {
    saveSession({ signal, query, dataText })
  }, [signal, query, dataText])

  function loadSample(next: Signal) {
    setSignal(next)
    setQuery(SAMPLES[next].query)
    setDataText(JSON.stringify(SAMPLES[next].data, null, 2))
    setTrace(null)
    setError(null)
  }

  function recall(entry: HistoryEntry) {
    setSignal(entry.signal)
    setQuery(entry.query)
  }

  async function run() {
    setError(null)
    setBusy(true)
    try {
      const data = JSON.parse(dataText)
      const resp = await requestTrace(query, signal, data)
      setHistory(pushHistory({ signal, query }))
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
          <textarea
            className="query-input"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter' && !e.shiftKey) {
                e.preventDefault()
                run()
              }
            }}
            placeholder="severity_number > 9"
            spellCheck={false}
            rows={1}
          />
        </label>

        <button onClick={run} disabled={busy || !protosReady}>
          {busy ? 'Tracing...' : protosReady ? 'Trace' : 'Loading protos...'}
        </button>
      </div>

      {history.length > 0 && (
        <div className="history">
          <span className="history-label">Recent</span>
          <div className="history-list">
            {history.map((entry, i) => (
              <div key={`${entry.signal}:${entry.query}:${i}`} className="history-item">
                <button
                  className="history-recall"
                  title={`${entry.signal}: ${entry.query}`}
                  onClick={() => recall(entry)}
                >
                  <span className="history-signal">{entry.signal}</span>
                  <code>{entry.query}</code>
                </button>
                <button
                  className="history-delete"
                  aria-label="remove"
                  title="Remove"
                  onClick={() => setHistory(removeHistory(entry))}
                >
                  {'\u00d7'}
                </button>
              </div>
            ))}
          </div>
          <button className="history-clear" onClick={() => setHistory(clearHistory())}>
            Clear
          </button>
        </div>
      )}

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
          {!error && trace && (
            <>
              {trace.error && <pre className="error">Evaluation failed: {trace.error}</pre>}
              <TraceTree root={trace.root} />
            </>
          )}
          {!error && !trace && <p className="hint">Trace an expression to see its tree.</p>}
        </section>
      </div>
    </div>
  )
}
