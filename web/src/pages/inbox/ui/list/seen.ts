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

/** Keep the reply count independent of the new-request dot. Existing local marks still count as read. */
export function seenAfter(seen: Seen, entries: readonly RequestEntry[], opened: string | undefined): Seen {
  const current = entries.find((entry) => entry.key === opened)
  if (!current) return seen
  const count = threadOf(current).length
  return seen[current.key] === count ? seen : { ...seen, [current.key]: count }
}

/** A brief visit while moving through the list does not clear the dot on an unseen request. */
export function useSeen(entries: readonly RequestEntry[], opened: string | undefined, isReady: boolean): Seen {
  const [seen, setSeen] = useState<Seen>(loadSeen)
  const entry = entries.find((one) => one.key === opened)
  const key = isReady ? entry?.key : undefined
  const count = entry && threadOf(entry).length
  useEffect(() => {
    if (key === undefined || count === undefined || seen[key] === count) return
    const mark = () => {
      const next = seenAfter(seen, entries, key)
      saveSeen(next)
      setSeen(next)
    }
    if (seen[key] !== undefined) return mark()
    const timer = window.setTimeout(mark, 1200)
    return () => window.clearTimeout(timer)
  }, [key, count, seen])
  return seen
}
