import type { TaggedEvent } from '../../model/activity/stream'

/** How many of a person's latest events show, and how far back they go. */
export const RECENT_SHOWN = 8
export const RECENT_WINDOW_MS = 6 * 3_600_000

/**
 * The events that are a person's: the messages they sent or were sent, what was added for them, and the pull requests they opened or merged, by the runtime's
 * name for them in the team the event came from (`nameIn`, by `org/team`: a name is only theirs within the team that gives it). The names are the node's
 * (`agentParties`), never worked out from a label. Newest first, within the window and at most `RECENT_SHOWN`; the moves of their tasks come with the refs of
 * the tasks they hold (`refs`).
 */
export function recentOf(events: readonly TaggedEvent[], nameIn: ReadonlyMap<string, string>, refs: ReadonlySet<string>, now: number): TaggedEvent[] {
  const since = now - RECENT_WINDOW_MS
  const isTheirs = ({ org, team, event }: TaggedEvent): boolean => {
    // The moves of the tasks they hold are theirs whichever team reports them.
    if (event.kind === 'statusChanged') return refs.has(event.ref)
    const name = nameIn.get(`${org}/${team}`)
    if (name === undefined) return false
    switch (event.kind) {
      case 'message':
        return event.from === name || event.to === name // shown-ok(lookup): the name whose events are kept, never drawn as it is
      case 'itemAdded':
        return event.assignee === name
      case 'prOpened':
      case 'prMerged':
        return event.by === name
    }
  }
  return events
    .filter((tagged) => Date.parse(tagged.event.at) >= since && isTheirs(tagged))
    .toSorted((a, b) => Date.parse(b.event.at) - Date.parse(a.event.at))
    .slice(0, RECENT_SHOWN)
}
