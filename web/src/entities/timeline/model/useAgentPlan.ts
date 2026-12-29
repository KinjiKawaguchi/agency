// What one agent plans, does and did, read from the timelines of each team it works in (docs/protocol.md, "Timeline"). The read lasts as long as
// whatever shows it is on the screen: it is made again every half minute, and stops with the last one that reads it.
import { queryOptions, useQueryClient } from '@tanstack/react-query'
import { ApiError, type ApiClient } from '@/api/client'
import { timelinesCalls, type AgentTimeline, type Timelines } from '@/api/calls/timelines'
import { useApi } from '@/api/context'
import { failureText } from '@/api/failure'
import { POLL_MS } from '@/api/queries'
import { useI18n } from '@/i18n'
import { readAgain } from '@/reading/readAgain'
import { errorOf } from '@/reading/reading'
import { useReadParts, type ReadPart } from '@/reading/useReadParts'
import { shownPlan, type Progress } from './shownPlan'

/** A team an agent works in, with the name that team's runtime has for it: a timeline is kept under that name, which another team may give to someone else. */
export interface AgentPlace {
  org: string
  team: string
  name: string
}

export interface PlanOfTeam {
  org: string
  team: string
  agent: AgentTimeline
  /** The time of the answer, against which how long a step has taken is worked out. */
  generatedAt: string
}

export type AgentPlanReading =
  /** No team lets the viewer see it: the part is not there at all. */
  | { status: 'hidden' }
  | { status: 'loading' }
  | { status: 'failed'; why: string; retry: () => void }
  /**
   * `plans` holds only the teams that have something to say of the agent. `isWhole` says that every team answered: only then is no plan an agent with no plan. `failed` is
   * the team that could not be read while another was.
   */
  | { status: 'ready'; progress: Progress; plans: readonly PlanOfTeam[]; isWhole: boolean; failed: { why: string; retry: () => void } | undefined }

/** The node says the viewer is not to see the team's (403), or has no such thing for them (404: they, or the team, left the org). What was read before does not stay. */
const isRefused = (error: Error | undefined): boolean => error instanceof ApiError && (error.status === 403 || error.status === 404)

const isForbidden = (error: Error | null): boolean => error instanceof ApiError && error.status === 403

const timelinesQuery = (api: ApiClient, { org, team }: AgentPlace) =>
  queryOptions({
    queryKey: ['timelines', org, team],
    queryFn: ({ signal }) => api.calls(timelinesCalls).timelines(org, team, signal),
    // A refusal of the person is final until the page is opened again; a team that is not there may come back.
    refetchInterval: (query) => (isForbidden(query.state.error) ? false : POLL_MS),
    refetchOnWindowFocus: (query) => !isForbidden(query.state.error),
    refetchOnReconnect: (query) => !isForbidden(query.state.error),
  })

const hasSomething = (agent: AgentTimeline): boolean => agent.isUnreadable || agent.steps.length > 0 || agent.runs.length > 0

function planOf(place: AgentPlace, answer: Timelines): readonly PlanOfTeam[] {
  const agent = answer.agents.find((one) => one.name === place.name)
  return agent === undefined || !hasSomething(agent) ? [] : [{ org: place.org, team: place.team, agent, generatedAt: answer.generatedAt }]
}

function progressOfAll(plans: readonly PlanOfTeam[]): Progress {
  return plans.reduce(
    (sum, { agent, generatedAt }) => {
      const { done, total } = shownPlan(agent, generatedAt).progress
      return { done: sum.done + done, total: sum.total + total }
    },
    { done: 0, total: 0 },
  )
}

/** The plan of an agent in the given places; `undefined` while the places themselves are not known yet. */
export function useAgentPlan(places: readonly AgentPlace[] | undefined): AgentPlanReading {
  const { t } = useI18n()
  const api = useApi()
  const queryClient = useQueryClient()
  const asked = places ?? [] // stand-in-ok(optional): places that are not known yet ask for nothing, and are answered with loading below
  const parts = useReadParts<Timelines, string[]>(asked.map((place) => timelinesQuery(api, place)))
  if (places === undefined) return { status: 'loading' }
  const allowed = places.flatMap((place, index) => {
    const part = parts[index] as ReadPart<Timelines>
    return isRefused(part.failure) ? [] : [{ place, reading: part.reading }]
  })
  if (places.length > 0 && allowed.length === 0) return { status: 'hidden' }
  const answered = allowed.flatMap(({ place, reading }) => (reading.status === 'complete' ? [{ place, answer: reading.value, refreshFailed: reading.refreshFailed }] : []))
  const unread = allowed.flatMap(({ place, reading }) => (reading.status === 'unreadable' ? [{ place, why: failureText(t, errorOf(reading.failures)) }] : []))
  if (answered.length + unread.length < allowed.length) return { status: 'loading' }
  const retry = () => {
    for (const { place } of unread) void readAgain(queryClient, timelinesQuery(api, place).queryKey)
    // `readAgain` leaves a read that has an answer as it is, so a team whose earlier answer is kept is asked again here.
    for (const { place, refreshFailed } of answered) {
      if (refreshFailed !== undefined) void queryClient.refetchQueries({ queryKey: timelinesQuery(api, place).queryKey, exact: true })
    }
  }
  const [firstUnread] = unread
  if (answered.length === 0 && firstUnread !== undefined) return { status: 'failed', why: firstUnread.why, retry }
  const why = firstUnread?.why ?? answered.find((one) => one.refreshFailed !== undefined)?.refreshFailed
  const plans = answered.flatMap(({ place, answer }) => planOf(place, answer))
  const isWhole = answered.length === places.length
  // A team that was left out may hold a plan: with none to show and no failure to say, the record is not known, and the part is not there.
  if (!isWhole && plans.length === 0 && why === undefined) return { status: 'hidden' }
  return { status: 'ready', progress: progressOfAll(plans), plans, isWhole, failed: why === undefined ? undefined : { why, retry } }
}
