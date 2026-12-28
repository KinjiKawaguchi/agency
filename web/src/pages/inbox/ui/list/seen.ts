import { useEffect, useState } from 'react'
import type { RequestEntry } from '../../model/entries'

/** How many posts of each request the viewer has read, by the request's key: a reply after that is new. */
export type Seen = Readonly<Record<string, number>>

const STORAGE_KEY = 'agency.inbox.seen'

export function loadSeen(): Seen {
  try {
    const stored: unknown = JSON.parse(window.localStorage.getItem(STORAGE_KEY) ?? '{}')
    return typeof stored === 'object' && stored !== null && !Array.isArray(stored) ? Object.fromEntries(Object.entries(stored).filter((entry): entry is [string, number] => Number.isInteger(entry[1]))) : {}
  } catch {
    return {}
  }
}

function saveSeen(seen: Seen): void {
  try {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(seen))
  } catch {
    // Not stored: what is new is told again the next time the page opens.
  }
}

const threadOf = (entry: RequestEntry) => entry.item.request.thread ?? [] /* stand-in-ok(optional): the node leaves the thread out when a request has none, in an answer that has come */

/** The replies of the team after the ones the viewer has read; a request the viewer has not met before has none new, as everything in it is new alike. */
export function unreadOf(entry: RequestEntry, seen: Seen): number {
  const read = seen[entry.key]
  return read === undefined ? 0 : threadOf(entry).slice(read).filter((message) => message.by === undefined).length
}

/** The record after the viewer has met these requests (a first sight reads what is there) and opened one (it is read to its end). */
export function seenAfter(seen: Seen, entries: readonly RequestEntry[], opened: string | undefined): Seen {
  const next = { ...seen }
  for (const entry of entries) if (next[entry.key] === undefined || entry.key === opened) next[entry.key] = threadOf(entry).length
  return Object.keys(next).length === Object.keys(seen).length && Object.entries(next).every(([key, count]) => seen[key] === count) ? seen : next
}

/** What the viewer has read, kept in the browser; the request that is open is read as it is shown. */
export function useSeen(entries: readonly RequestEntry[], opened: string | undefined, isReady: boolean): Seen {
  const [seen, setSeen] = useState<Seen>(loadSeen)
  // Before the teams have answered there is nothing to meet: a first sight of a request is the first time it is on the screen.
  useEffect(() => {
    if (!isReady) return
    setSeen((now) => {
      const next = seenAfter(now, entries, opened)
      if (next !== now) saveSeen(next)
      return next
    })
  }, [entries, opened, isReady])
  return seen
}
