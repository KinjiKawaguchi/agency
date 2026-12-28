import type { Who } from '@/entities/participant'
import type { RequestEntry } from '../../../model/entries'

/** Someone who raised a request the list holds, and the team it is from. */
export interface Raiser extends Who {
  org: string
  team: string
}

/** Whoever raised the requests of the list, each once for each team they raised one in. */
export function raisersOf(entries: readonly RequestEntry[]): readonly Raiser[] {
  const found = new Map<string, Raiser>()
  for (const entry of entries) {
    const key = JSON.stringify([entry.org, entry.team, entry.raisedBy])
    if (!found.has(key)) found.set(key, { org: entry.org, team: entry.team, name: entry.raisedBy, kind: entry.item.drafter?.kind })
  }
  return [...found.values()]
}
