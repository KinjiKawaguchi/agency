import { isStillReading } from './stillReading'
import { HOURS_UP_TO_DAYS } from './metricsApi'
import { infiniteQueryOptions, queryOptions, skipToken, useQueries, useQuery, useSuspenseQuery } from '@tanstack/react-query'
import { ApiError, type ApiClient } from './client'
import { useApi } from './context'
import type { Me, OrgRef, TeamRef } from './clientApi'
import { isRetryable, RETRY_DELAYS_MS, withRetry } from './retry'
import { named, toTeam, withoutDecided, type Team } from './teams'
import { useOutbox } from '../outbox/OutboxProvider'

export const POLL_MS = 30_000

/** How often the device list is read while a screen that shows a device waiting is open. A hidden tab does not poll. */
export const DEVICES_LIVE_MS = 4_000

export const meQuery = (api: ApiClient) => queryOptions({ queryKey: ['me'], queryFn: () => api.me(), refetchInterval: POLL_MS })

export const TEAM_KEY = ['team'] as const

/** What is known of one team: still loading, could not be loaded (and when it gave up), or its snapshot. */
export type TeamState = { status: 'loading' } | { status: 'failed'; error: Error; at: number } | { status: 'ready'; team: Team }

/** What a read of a team answers: a team that could not be read is an answer, so that the others are still shown. */
export type TeamResult = Exclude<TeamState, { status: 'loading' }>

/**
 * The node said the team is not there (404: a team the org lists that no node runs). That is its answer, the same at every read until the org
 * changes: the poll does not read it again, and a team that could not be read says no time it will be tried again, only its button.
 */
export function isNotThere(state: TeamState | undefined): boolean {
  // Stryker disable next-line all: it narrows the type; a state that is not failed has no error, so the line below answers false for it as well.
  if (state?.status !== 'failed') return false
  return state.error instanceof ApiError && state.error.status === 404
}

const retryDelaysOf = (meta: Record<string, unknown> | undefined): readonly number[] =>
  Array.isArray(meta?.retryDelays) ? (meta.retryDelays as number[]) : RETRY_DELAYS_MS

/** Where a team's read says that it is failing while it is still tried again: the error of the last try, or none. A read is said to be failing from the try `FAILING_FROM`. */
export const TEAM_FAILING_KEY = ['team-failing'] as const

/**
 * The try, counting from 0, whose failure is the first that is said: the fourth read, made after the waits of 1, 2 and 4 seconds, so a read is said to be failing about 7 seconds
 * after it began (before that a node that is starting up would flash a failure and then the list), and well before the half minute of all the tries.
 */
const FAILING_FROM = 3

/**
 * One read of a team's view. A retryable failure (the node answers 503 while the view is not ready) is
 * tried again with backoff, and the query stays pending meanwhile: it is loading, not failed. When the
 * tries are used up the failure is the answer, unless there is an earlier view to keep showing; the next poll
 * tries again, unless the node said the team is not there (`isNotThere`). An aborted read throws, as every read does. While it is tried again it says it is failing (`TEAM_FAILING_KEY`) once its tries have failed for about 7 seconds.
 */
export const teamQuery = (api: ApiClient, org: string, team: string) =>
  queryOptions({
    queryKey: [...TEAM_KEY, org, team],
    queryFn: async ({ client, queryKey, signal, meta }): Promise<TeamResult> => {
      try {
        const failing = [...TEAM_FAILING_KEY, org, team]
        const snapshot = await withRetry(() => api.teamSnapshot(org, team), retryDelaysOf(meta), signal, (attempt, failure) => {
          if (attempt >= FAILING_FROM) client.setQueryData(failing, { error: failure instanceof Error ? failure : new Error(String(failure)) })
        })
        client.setQueryData(failing, { error: null })
        return { status: 'ready', team: toTeam(snapshot) }
      } catch (error) {
        if (signal.aborted) throw error
        const previous = client.getQueryData<TeamResult>(queryKey)
        // A refresh that fails keeps the view already shown; only a first read, or a final refusal, shows the failure.
        if (previous?.status === 'ready' && isRetryable(error)) return previous
        return { status: 'failed', error: error instanceof Error ? error : new Error(String(error)), at: Date.now() }
      }
    },
    // Fresh for half a poll: a region that has just suspended on this read must not read it again as it mounts.
    staleTime: POLL_MS / 2,
    refetchInterval: (query) => (isNotThere(query.state.data) ? false : POLL_MS),
    retry: false,
  })

export const DEVICES_KEY = ['devices'] as const

/** How often the device list is read: `pollMs`, unless the client was made with another (a test's). */
export const devicesPoll = (query: { meta?: Record<string, unknown> | undefined }, pollMs: number | false): number | false =>
  typeof query.meta?.devicesPollMs === 'number' ? query.meta.devicesPollMs : pollMs

/** The account's devices. A device waiting to be added polls quickly, to notice when it is. */
export const devicesQuery = (api: ApiClient, pollMs: number | false = POLL_MS) =>
  queryOptions({ queryKey: DEVICES_KEY, queryFn: () => api.devices(), refetchInterval: (query) => devicesPoll(query, pollMs) })

export const DECISIONS_KEY = ['decisions'] as const

export const RECENT_DECISIONS = 20

/** The most entries the node gives of its decision log in one read. */
export const MOST_DECISIONS = 200

/** The whole of what the node gives of the log in one read, for what is counted over it (not polled: read when it is asked for). */
export const allDecisionsQuery = (api: ApiClient) => queryOptions({ queryKey: [...DECISIONS_KEY, MOST_DECISIONS], queryFn: () => api.decisions(MOST_DECISIONS) })

export const decisionsQuery = (api: ApiClient) =>
  queryOptions({ queryKey: [...DECISIONS_KEY, RECENT_DECISIONS], queryFn: () => api.decisions(RECENT_DECISIONS), refetchInterval: POLL_MS })

export const orgDefinitionQuery = (api: ApiClient, org: string) =>
  queryOptions({ queryKey: ['org-definition', org], queryFn: () => api.orgDefinition(org), staleTime: POLL_MS })

export const usageQuery = (api: ApiClient, org: string, team: string, days: number) =>
  queryOptions({ queryKey: ['usage', org, team, days], queryFn: () => api.usage(org, team, days), staleTime: 2 * POLL_MS })

/** How soon the evaluation asks again while a team is still being read. */
export const READING_AGAIN_MS = 5_000

export const evaluationQuery = (api: ApiClient, org: string, days: number) =>
  queryOptions({
    queryKey: ['evaluation', org, days],
    queryFn: () => api.evaluation(org, days),
    staleTime: 2 * POLL_MS,
    // A team the node is still reading is asked for again by itself, until its numbers are in.
    refetchInterval: (query) => (query.state.data?.unavailable?.some((one) => isStillReading(one.reason)) === true ? (typeof query.meta?.evaluationReadingMs === 'number' ? query.meta.evaluationReadingMs : READING_AGAIN_MS) : false),
  })

/** An org's members, devices, open seats and what waits for the root key: the owner's. */
export const membersQuery = (api: ApiClient, org: string) => queryOptions({ queryKey: ['members', org], queryFn: () => api.orgMembers(org), staleTime: 2 * POLL_MS })
/** An org's chart of people and agents, as the node works it out. */
export const orgChartQuery = (api: ApiClient, org: string) => queryOptions({ queryKey: ['org-chart', org], queryFn: () => api.orgChart(org), staleTime: 2 * POLL_MS })

/** What every read of the owner's conversations with agents is keyed under. */
export const CONVERSATIONS_KEY = ['conversations'] as const

/** The agents the account may talk to. */
export const conversationsQuery = (api: ApiClient) => queryOptions({ queryKey: CONVERSATIONS_KEY, queryFn: () => api.conversations(), staleTime: 5_000 })

/** One conversation. Read again soon after a change and less often when quiet, while its page is open (`refetchInterval` is the page's). */
export const conversationQuery = (api: ApiClient, org: string, team: string, talkWith: string) =>
  queryOptions({ queryKey: [...CONVERSATIONS_KEY, org, team, talkWith], queryFn: () => api.conversation(org, team, talkWith), staleTime: 2_000 })

/** What every read of the owner's tickets is keyed under, so that a decision that changes one makes them all read again. */
export const TICKETS_KEY = ['tickets'] as const

/** The owner's tickets of an org: every team's epics and tickets. The node keeps each team's answer for a minute, so a read more often asks nothing new. */
export const ticketsQuery = (api: ApiClient, org: string) => queryOptions({ queryKey: [...TICKETS_KEY, org], queryFn: () => api.orgTickets(org), staleTime: 60_000 })

/** How many entries of an org's history one read asks for: the node's own default, so a page is what the node gives when asked for none. */
export const HISTORY_PAGE = 200

/** An org's change history, a page at a time from the oldest: the next page asks for the entries after the last version read, while the node says there are more. */
export const historyQuery = (api: ApiClient, org: string) =>
  infiniteQueryOptions({
    queryKey: ['history', org],
    queryFn: ({ pageParam }) => api.orgHistory(org, { ...(pageParam === undefined ? {} : { after: pageParam }), limit: HISTORY_PAGE }),
    initialPageParam: undefined as number | undefined,
    getNextPageParam: (last) => (last.more === true ? last.entries.at(-1)?.version : undefined),
    staleTime: 2 * POLL_MS,
  })

/**
 * Whether a read ended in the node's refusal of the numbers to this viewer: 403 for anyone who is not the owner, 404 for an org that is not theirs. The answer is the same at every
 * read, so a window that comes back, or a connection that returns, does not ask again (a query that failed with no data is stale at once, so `staleTime` cannot say it). A read that
 * failed in another way, a node that is down for one, is asked again as before.
 */
const isNotRefused = (error: unknown): boolean => !(error instanceof ApiError && (error.status === 403 || error.status === 404))

export const outcomesQuery = (api: ApiClient, org: string, days: number) =>
  queryOptions({
    queryKey: ['outcomes', org, days],
    queryFn: () => api.outcomes(org, days),
    staleTime: 2 * POLL_MS,
    refetchOnWindowFocus: (query) => isNotRefused(query.state.error),
    refetchOnReconnect: (query) => isNotRefused(query.state.error),
  })

/** The buckets of each hour are asked for with the hours (up to 7 days), which is what the trend draws from; a longer range has no hours. */
export const metricsQuery = (api: ApiClient, days: number) =>
  queryOptions({ queryKey: ['metrics', days], queryFn: () => api.metrics(days, days <= HOURS_UP_TO_DAYS), staleTime: 2 * POLL_MS })

export const NUMBER_HISTORY = 100

export const numberHistoryQuery = (api: ApiClient, org: string, kpi: string) =>
  queryOptions({ queryKey: ['number-history', org, kpi], queryFn: () => api.numberHistory(org, kpi, NUMBER_HISTORY), staleTime: 0 })

export const readingsQuery = (api: ApiClient, org: string) =>
  queryOptions({
    queryKey: ['readings', org],
    queryFn: () => api.readings(org),
    staleTime: 2 * POLL_MS,
    // The readings are the owner's, as the numbers are: a viewer refused them is not asked again when the window comes back.
    refetchOnWindowFocus: (query) => isNotRefused(query.state.error),
    refetchOnReconnect: (query) => isNotRefused(query.state.error),
  })

/** A team's weekly budget as the node computes it. */
export const budgetQuery = (api: ApiClient, org: string, team: string) =>
  queryOptions({ queryKey: ['budget', org, team], queryFn: () => api.budget(org, team), staleTime: 2 * POLL_MS })

export const effortQuery = (api: ApiClient, org: string, days: number) =>
  queryOptions({ queryKey: ['effort', org, days], queryFn: () => api.effort(org, days), staleTime: 2 * POLL_MS })

/** A team whose read ended in a failure: which team, and why and when it gave up. */
export interface UnreadTeam {
  org: string
  team: string
  label: string
  failure: { error: Error; at: number }
}

export interface Teams {
  me: Me | undefined
  teams: readonly Team[]
  isLoading: boolean
  /** The first failure of any read, the viewer's or a team's. */
  error: Error | null
  /** The teams that could not be read, each said in its own place while the others are shown. */
  unreadTeams: readonly UnreadTeam[]
  /** What keeps every request from being shown: the viewer's read failed, or no team was read. */
  listError: Error | null
  /** A read that has failed more than once and is still being tried again: the last error, or none. */
  failing: Error | null
}

/** The error a team's read says it is failing with, from what the reads of the teams put under `TEAM_FAILING_KEY`. */
const failingOf = (results: ReadonlyArray<{ data: unknown }>): Error | null => {
  for (const { data } of results) {
    const error = (data as { error?: Error | null } | undefined)?.error
    if (error != null) return error
  }
  return null
}

/** The viewer and every team they can reach, loaded together. A team that could not be read is left out and named in `error`. */
export function useTeams(): Teams {
  const api = useApi()
  const { hiddenKeys } = useOutbox()
  const me = useQuery(meQuery(api))
  const refs = (me.data?.orgs ?? [] /* stand-in-ok(routing): the list of team reads to make once the viewer is read; the loading flag of the hook says they are not there yet */).flatMap((org) => org.teams.map((team) => ({ org: org.id, team: team.id, label: team.label })))
  const results = useQueries({ queries: refs.map(({ org, team }) => teamQuery(api, org, team)) })
  const failed = results.find((result) => result.data?.status === 'failed')?.data
  const failing = useQueries({ queries: refs.map(({ org, team }) => ({ queryKey: [...TEAM_FAILING_KEY, org, team], queryFn: skipToken, staleTime: Infinity })) })
  const isLoading = me.isPending || results.some((result) => result.isPending)
  const error = me.error ?? results.find((result) => result.error !== null)?.error ?? (failed?.status === 'failed' ? failed.error : null)
  const isAnyTeamRead = results.some((result) => result.data?.status === 'ready')
  return {
    me: me.data,
    // The viewer's read, or a team's, that has failed more than once and is still being tried again: said while the tries go on, so that waiting is not the only thing shown for half a minute.
    failing: (me.failureCount > FAILING_FROM ? me.failureReason : null) ?? failingOf(failing),
    // What the owner decided and the node has not finished with is not waiting on anyone: it is off the pile, and off every count.
    teams: results.flatMap((result, index) => {
      const ref = refs[index]
      return ref !== undefined && result.data?.status === 'ready' ? [named(withoutDecided(result.data.team, hiddenKeys), ref.label)] : []
    }),
    isLoading,
    error,
    unreadTeams: results.flatMap((result, index) => {
      const ref = refs[index]
      // A team's read never throws but for a cancel: what failed is its answer.
      return ref !== undefined && result.data?.status === 'failed' ? [{ ...ref, failure: { error: result.data.error, at: result.data.at } }] : []
    }),
    listError: me.error ?? (isAnyTeamRead ? null : error),
  }
}

export interface OrgStates {
  org: OrgRef
  teams: ReadonlyArray<{ ref: TeamRef; state: TeamState }>
}

export interface TeamStates {
  me: Me | undefined
  orgs: readonly OrgStates[]
  /** The viewer's own account could not be read; nothing else can be shown. */
  error: Error | null
}

const refsOf = (me: Me | undefined): Array<{ org: string; team: string }> => (me?.orgs ?? [] /* stand-in-ok(routing): the list of team reads to make once the viewer is read; what is shown comes with its own loading state */).flatMap((org) => org.teams.map((team) => ({ org: org.id, team: team.id })))

function statesOf(me: Me | undefined, results: ReadonlyArray<{ data: TeamResult | undefined; error: Error | null }>, decided: ReadonlySet<string>): readonly OrgStates[] {
  const refs = refsOf(me)
  const stateOf = (org: string, team: string, label: string): TeamState => {
    const result = results[refs.findIndex((ref) => ref.org === org && ref.team === team)]
    // What the owner decided and the node has not finished with is not waiting on anyone: every reading of the teams leaves it out.
    if (result?.data?.status === 'ready') return { ...result.data, team: named(withoutDecided(result.data.team, decided), label) }
    if (result?.data !== undefined) return result.data
    return result?.error ? { status: 'failed', error: result.error, at: Date.now() } : { status: 'loading' }
  }
  return (me?.orgs ?? [] /* stand-in-ok(routing): no orgs are listed before the viewer is read; the callers show the viewer's own loading state, not these */).map((org) => ({ org, teams: org.teams.map((ref) => ({ ref, state: stateOf(org.id, ref.id, ref.label) })) }))
}

/**
 * Every team of every org, each with its own outcome, so that a team that cannot be read is shown as that
 * in its place. It reads the same queries as `useTeams`, so the two share what the page has already loaded.
 * `inBackground` keeps this reading's timer running while the tab is hidden (a hidden tab otherwise does not poll).
 */
export function useTeamStates({ inBackground = false }: { inBackground?: boolean } = {}): TeamStates {
  const api = useApi()
  const me = useQuery(meQuery(api))
  const { hiddenKeys } = useOutbox()
  const results = useQueries({ queries: refsOf(me.data).map(({ org, team }) => ({ ...teamQuery(api, org, team), refetchIntervalInBackground: inBackground })) })
  return { me: me.data, orgs: statesOf(me.data, results, hiddenKeys), error: me.error }
}

/**
 * The same, for a region under a Suspense boundary: it suspends only until the viewer has been read. Each team is
 * then `loading` (it is read, and tried again while the node says it is not ready: its place shows a skeleton),
 * `failed` (it kept failing: its place says so), or `ready`, so that one team that is slow never holds the
 * others back. Only the viewer's own account failing throws, to the region's error boundary.
 */
export function useSuspenseTeamStates(): { me: Me; orgs: readonly OrgStates[]; teams: readonly Team[]; loading: ReadonlySet<string> } {
  const api = useApi()
  const { data: me } = useSuspenseQuery(meQuery(api))
  const { hiddenKeys } = useOutbox()
  const results = useQueries({ queries: refsOf(me).map(({ org, team }) => teamQuery(api, org, team)) })
  const orgs = statesOf(me, results, hiddenKeys)
  const loading = new Set(orgs.flatMap(({ org, teams }) => teams.flatMap(({ ref, state }) => (state.status === 'loading' ? [`${org.id}/${ref.id}`] : []))))
  return { me, orgs, teams: orgs.flatMap(({ teams }) => teams.flatMap(({ state }) => (state.status === 'ready' ? [state.team] : []))), loading }
}

export const DESTINATIONS_KEY = ['destinations'] as const

/** What the node says about itself: read once, since its capabilities change only when it is replaced. */
export const aboutQuery = (api: ApiClient) => queryOptions({ queryKey: ['about'], queryFn: () => api.about(), staleTime: 10 * 60_000 })

/** The browsers the node sends notices to. */
/** A node without Web Push (or without APNs) answers 404 for its list: it sends notices nowhere of that kind, which is an answer, not a failure. */
const emptyWhenAbsent = async <T>(read: () => Promise<T>, none: T): Promise<T> => {
  try {
    return await read()
  } catch (error) {
    if (error instanceof ApiError && error.status === 404) return none
    throw error
  }
}

export const pushSubscriptionsQuery = (api: ApiClient) => queryOptions({ queryKey: [...DESTINATIONS_KEY, 'browsers'], queryFn: () => emptyWhenAbsent(() => api.pushSubscriptions(), { subscriptions: [] }), refetchInterval: POLL_MS })

/** The apps (APNs tokens) the node sends notices to: the owner's. */
export const pushTokensQuery = (api: ApiClient) => queryOptions({ queryKey: [...DESTINATIONS_KEY, 'apps'], queryFn: () => emptyWhenAbsent(() => api.pushTokens(), { tokens: [] }), refetchInterval: POLL_MS })
