import { useQuery } from '@tanstack/react-query'
import type { ActivityEvent } from '../../../api/activityApi'
import { useApi } from '../../../api/context'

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

/** What happened in a team in the last `EVENTS_HOURS` hours, read once for the team (the details of its tasks share it), and whether the node cut the answer (it gives the oldest first, up to a limit, so the newest may be missing). */
export function useTeamEvents(org: string, team: string) {
  const api = useApi()
  return useQuery({
    queryKey: ['task-events', org, team],
    queryFn: async ({ signal }) => {
      const answer = await api.activity(org, team, new Date(Date.now() - EVENTS_HOURS * 3_600_000).toISOString(), signal)
      return { events: answer.events, isCut: answer.truncated }
    },
    staleTime: 30_000,
  })
}
