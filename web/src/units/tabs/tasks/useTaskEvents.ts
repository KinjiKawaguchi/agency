import type { ActivityEvent } from '../../../api/activityApi'
import { ApiError } from '../../../api/errors'
import { useApi } from '../../../api/context'
import { mapReading, type Missing, type Reading } from '../../../reading/reading'
import { useRead } from '../../../reading/useRead'
import { activityCalls } from '../../../api/calls/activity'

/** How far back a detail looks for what happened to a task: the last six hours. */
export const EVENTS_HOURS = 6

/** The kinds of event that are about one item of the board (a message between agents is about none). */
type OfAnItem = Exclude<ActivityEvent, { kind: 'message' }>

const isOfAnItem = (event: ActivityEvent): event is OfAnItem => event.kind !== 'message'

/** The events that are about the item `ref`: its own, and the pull requests that name it as their issue. Newest first. */
export function eventsOf(events: readonly ActivityEvent[], ref: string): readonly OfAnItem[] {
  return events
    .filter(isOfAnItem)
    .filter((event) => event.ref === ref || ('issue' in event && event.issue === ref))
    .sort((a, b) => Date.parse(b.at) - Date.parse(a.at))
}

/** The events that are about a project: its own, those of its tasks (their `epic` is the project), and the pull requests of those. Newest first. */
export function eventsOfProject(events: readonly ActivityEvent[], ref: string): readonly OfAnItem[] {
  return events
    .filter(isOfAnItem)
    .filter((event) => event.ref === ref || event.epic === ref || ('issue' in event && event.issue === ref))
    .sort((a, b) => Date.parse(b.at) - Date.parse(a.at))
}

/**
 * Whether a failed read says that the team does not report activity: the node answers 404 for a team whose runtime does not offer it, and an older node for a route it does not have. That is
 * not a read that failed (no retry changes it), and it is not "nothing happened" either.
 */
export const isNotReported = (reading: Reading<readonly ActivityEvent[]>): boolean =>
  reading.status === 'unreadable' && reading.failures.some((failure) => failure.cause instanceof ApiError && failure.cause.status === 404)

// Stryker disable next-line all: the name only keeps this read apart from the others of the app; nothing reads it
const EVENTS_KEY = 'task-events'

/** What a cut answer lacks: the node gives the events oldest first, up to a limit, so the newest may have been left out. */
export const NEWEST_EVENTS: Missing = { part: 'the newest events', state: 'partial' }

/**
 * What happened in a team in the last `EVENTS_HOURS` hours, read once for the team (the details of its tasks share it): `complete` when the node gave the answer whole,
 * `partial` (what it gave is `readSoFar`) when it cut the answer, `unreadable` when the read failed, and `loading` until it answers.
 */
export function useTeamEvents(org: string, team: string): Reading<readonly ActivityEvent[]> {
  const api = useApi()
  const answer = useRead(
    {
      queryKey: [EVENTS_KEY, org, team],
      queryFn: async ({ signal }) => {
        const read = await api.calls(activityCalls).activity(org, team, new Date(Date.now() - EVENTS_HOURS * 3_600_000).toISOString(), signal)
        return { events: read.events, isCut: read.truncated }
      },
      staleTime: 30_000,
    },
    (read) => (read.isCut ? [NEWEST_EVENTS] : []),
  )
  return mapReading(answer, (read) => read.events)
}
