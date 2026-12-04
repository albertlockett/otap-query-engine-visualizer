// Persists editor state and recent queries to localStorage so a refresh keeps your place.

import type { Signal } from './types'

const SESSION_KEY = 'expr-visualizer.session'
const HISTORY_KEY = 'expr-visualizer.history'
const HISTORY_LIMIT = 20

/** The editor state restored on load. */
export interface Session {
  signal: Signal
  query: string
  dataText: string
}

/** One remembered query, with the signal it ran against. */
export interface HistoryEntry {
  signal: Signal
  query: string
}

export function loadSession(): Session | null {
  try {
    const raw = localStorage.getItem(SESSION_KEY)
    return raw ? (JSON.parse(raw) as Session) : null
  } catch {
    return null
  }
}

export function saveSession(session: Session): void {
  try {
    localStorage.setItem(SESSION_KEY, JSON.stringify(session))
  } catch {
    // Storage may be unavailable (private mode, quota); losing persistence is acceptable.
  }
}

export function loadHistory(): HistoryEntry[] {
  try {
    const raw = localStorage.getItem(HISTORY_KEY)
    return raw ? (JSON.parse(raw) as HistoryEntry[]) : []
  } catch {
    return []
  }
}

/** Prepends an entry, drops an earlier duplicate of the same query+signal, and caps the list. */
export function pushHistory(entry: HistoryEntry): HistoryEntry[] {
  const query = entry.query.trim()
  if (!query) return loadHistory()

  const existing = loadHistory().filter(
    (e) => !(e.query === query && e.signal === entry.signal),
  )
  const next = [{ signal: entry.signal, query }, ...existing].slice(0, HISTORY_LIMIT)
  try {
    localStorage.setItem(HISTORY_KEY, JSON.stringify(next))
  } catch {
    // See saveSession.
  }
  return next
}

/** Removes the entry matching `query` and `signal`, returning the remaining list. */
export function removeHistory(entry: HistoryEntry): HistoryEntry[] {
  const next = loadHistory().filter(
    (e) => !(e.query === entry.query && e.signal === entry.signal),
  )
  try {
    localStorage.setItem(HISTORY_KEY, JSON.stringify(next))
  } catch {
    // See saveSession.
  }
  return next
}

export function clearHistory(): HistoryEntry[] {
  try {
    localStorage.removeItem(HISTORY_KEY)
  } catch {
    // See saveSession.
  }
  return []
}
