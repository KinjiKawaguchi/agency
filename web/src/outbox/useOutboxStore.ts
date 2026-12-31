import { useCallback, useEffect, useRef, useState } from 'react'
import type { OutboxEntry } from './entry'
import { loadOutbox, OUTBOX_STORAGE_KEY, outboxFrom, readOutbox, saveOutbox } from './storage'

type Entries = readonly OutboxEntry[]
type Changes = ReadonlyMap<string, OutboxEntry | undefined>

function withChanges(entries: Entries, changes: Changes): Entries {
  if (changes.size === 0) return entries
  const both = new Map(entries.map((entry) => [entry.id, entry]))
  for (const [id, value] of changes) {
    if (value === undefined) both.delete(id)
    else both.set(id, value)
  }
  return [...both.values()]
}

function changesBetween(before: Entries, after: Entries): Changes {
  const remaining = new Map(after.map((entry) => [entry.id, entry]))
  const previous = new Map(before.map((entry) => [entry.id, entry]))
  return new Map([...new Set([...previous.keys(), ...remaining.keys()])].flatMap((id) => {
    const next = remaining.get(id)
    return previous.get(id) === next ? [] : [[id, next]]
  }))
}

/** Apply only this tab’s change to the current store. An unavailable store leaves the same edits in memory. */
export function useOutboxStore(onDiscard: (entry: OutboxEntry) => void) {
  const [entries, setEntries] = useState<Entries>(loadOutbox)
  const current = useRef(entries)
  const unsaved = useRef<Changes>(new Map())
  const show = useCallback((next: Entries) => {
    current.current = next
    setEntries(next)
  }, [])
  const commit = useCallback((change: (entries: Entries) => Entries) => {
    const stored = readOutbox()
    const before = stored === undefined ? current.current : withChanges(stored, unsaved.current)
    const after = change(before)
    if (after === before) return
    const saved = saveOutbox(after)
    unsaved.current = saved ? new Map() : stored === undefined ? new Map([...unsaved.current, ...changesBetween(before, after)]) : changesBetween(stored, after)
    show(after)
  }, [show])

  useEffect(() => {
    const onStorage = (event: StorageEvent): void => {
      if (event.key !== OUTBOX_STORAGE_KEY && event.key !== null) return
      const stored = readOutbox()
      if (stored === undefined) return
      const after = withChanges(stored, unsaved.current)
      show(after)
      if (event.key !== OUTBOX_STORAGE_KEY) return
      try {
        const remaining = new Set(outboxFrom(event.newValue).map((entry) => entry.id))
        for (const entry of outboxFrom(event.oldValue)) {
          if (entry.kind === 'answer' && entry.phase === 'failed' && !remaining.has(entry.id) && !after.some((one) => one.id === entry.id)) onDiscard(entry)
        }
      } catch {
        // A malformed storage event supplies no evidence of a discard.
      }
    }
    window.addEventListener('storage', onStorage)
    return () => window.removeEventListener('storage', onStorage)
  }, [onDiscard, show])

  return { entries, commit }
}
