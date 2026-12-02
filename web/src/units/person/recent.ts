import type { TaggedEvent } from '../../live/stream'

/** How many of a person's latest events show, and how far back they go. */
export const RECENT_SHOWN = 8
export const RECENT_WINDOW_MS = 6 * 3_600_000

/**
 * The events that are a person's: the messages they sent or were sent, what was added for them, and the pull requests they opened or merged, by the runtime's
 * name for them. The names are the node's (`agentParties`), never worked out from a label. Newest first, within the window and at most `RECENT_SHOWN`; the moves of
 * their tasks come with the refs of the tasks they hold (`refs`).
 */
export function recentOf(events: readonly TaggedEvent[], names: ReadonlySet<string>, refs: ReadonlySet<string>, now: number): TaggedEvent[] {
  const since = now - RECENT_WINDOW_MS
  const isTheirs = ({ event }: TaggedEvent): boolean => {
    switch (event.kind) {
      case 'message':
        return names.has(event.from) || names.has(event.to) // shown-ok(lookup): the names whose events are kept, never drawn as they are
      case 'itemAdded':
        return event.assignee !== undefined && names.has(event.assignee)
      case 'prOpened':
      case 'prMerged':
        return event.by !== undefined && names.has(event.by)
      case 'statusChanged':
        return refs.has(event.ref)
    }
  }
  return events
    .filter((tagged) => Date.parse(tagged.event.at) >= since && isTheirs(tagged))
    .toSorted((a, b) => Date.parse(b.event.at) - Date.parse(a.event.at))
    .slice(0, RECENT_SHOWN)
}
