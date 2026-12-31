import { queryOptions, type QueryClient } from '@tanstack/react-query'
import type { About } from './clientApi'
import { ApiError, type ApiClient } from './client'
import { nextMoment } from './moves'
import { isRetryable, RETRY_DELAYS_MS, withRetry } from './retry'
import { toTeam, type Team } from './teams'

export const POLL_MS = 30_000

/** How often the device list is read while a screen that shows a device waiting is open. A hidden tab does not poll. */
export const DEVICES_LIVE_MS = 4_000

/** For how long the first answer of a read that is made before the app is drawn (app/readAhead.ts) serves the screens that are opened while the page loads. */
const LOADING_MS = 5_000

/** The first answer serves the whole load of the page; after a later one, each screen that is opened reads anew. */
const freshWhileLoading = (query: { state: { dataUpdateCount: number } }): number => (query.state.dataUpdateCount <= 1 ? LOADING_MS : 0)

/**
 * The viewer. The first answer is asked for before the app is drawn (app/readAhead.ts) and serves every screen of that load; after a later one each screen that is opened reads the viewer
 * anew, since that is where a change that waits for a signature is seen.
 */
export const meQuery = (api: ApiClient) =>
  queryOptions({ queryKey: ['me'], queryFn: () => api.me(), refetchInterval: POLL_MS, staleTime: freshWhileLoading })

export const TEAM_KEY = ['team'] as const

/** What is known of one team: still loading, could not be loaded (and when it gave up), or its snapshot. */
export type TeamState = { status: 'loading' } | { status: 'failed'; error: Error; at: number } | { status: 'ready'; team: Team }

/**
 * What a read of a team answers: a team that could not be read is an answer, so that the others are still shown. A snapshot keeps the moment its call was made (`nextMoment`), by which
 * it is known whether it can hold a write (`withMoves`).
 */
export type TeamResult = Extract<TeamState, { status: 'failed' }> | (Extract<TeamState, { status: 'ready' }> & { began: number })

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
export const FAILING_FROM = 3

const supportsGroups = ({ capabilities }: About): boolean => capabilities.includes('requestHolds') && capabilities.includes('requestTalk')

// Only the owner's pages discover capabilities from /about. The guest already has the answer from /me.
async function requestGroups(client: QueryClient, api: ApiClient): Promise<boolean> {
  const viewer = client.getQueryData(meQuery(api).queryKey)
  if (viewer === undefined) return false
  if (viewer.guest !== undefined) return viewer.supportsRequestGroups === true
  return supportsGroups(await client.fetchQuery(aboutQuery(api)))
}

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
        const isApart = await requestGroups(client, api).catch(() => false)
        let began = 0
        const read = () => {
          began = nextMoment()
          return isApart ? api.teamSnapshot(org, team, true) : api.teamSnapshot(org, team)
        }
        const snapshot = await withRetry(read, retryDelaysOf(meta), signal, (attempt, failure) => {
          if (attempt >= FAILING_FROM) client.setQueryData(failing, { error: failure instanceof Error ? failure : new Error(String(failure)) })
        })
        client.setQueryData(failing, { error: null })
        return { status: 'ready', team: toTeam(snapshot, isApart), began }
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

/**
 * The newest of the log. Its first answer is asked for before the app is drawn (app/readAhead.ts) and serves every screen that is opened while the page loads. A person who comes back to the
 * window has it read anew even then, since a decision made elsewhere is told from it.
 */
export const decisionsQuery = (api: ApiClient) =>
  queryOptions({
    queryKey: [...DECISIONS_KEY, RECENT_DECISIONS],
    queryFn: () => api.decisions(RECENT_DECISIONS),
    refetchInterval: POLL_MS,
    staleTime: freshWhileLoading,
    refetchOnWindowFocus: 'always',
  })

/** One decision, opened from the recent ones, with the request it answered. */
// Stryker disable next-line StringLiteral: no read or write names the keys of `decisionQuery` by more than `DECISIONS_KEY`, so any word in the middle keeps one decision's key its own
export const decisionQuery = (api: ApiClient, id: string) => queryOptions({ queryKey: [...DECISIONS_KEY, 'one', id], queryFn: () => api.decision(id) })

export const orgDefinitionQuery = (api: ApiClient, org: string) =>
  queryOptions({ queryKey: ['org-definition', org], queryFn: () => api.orgDefinition(org), staleTime: POLL_MS })

/** What every read of the owner's conversations with agents is keyed under. */
export const CONVERSATIONS_KEY = ['conversations'] as const

/** The agents the account may talk to. */
export const conversationsQuery = (api: ApiClient) => queryOptions({ queryKey: CONVERSATIONS_KEY, queryFn: () => api.conversations(), staleTime: 5_000 })

/** One conversation. Read again soon after a change and less often when quiet, while its page is open (`refetchInterval` is the page's). */
export const conversationQuery = (api: ApiClient, org: string, team: string, talkWith: string) =>
  queryOptions({ queryKey: [...CONVERSATIONS_KEY, org, team, talkWith], queryFn: () => api.conversation(org, team, talkWith), staleTime: 2_000 })

/** What every read of the owner's tickets is keyed under, so that a decision that changes one makes them all read again. */
export const TICKETS_KEY = ['tickets'] as const

export const DESTINATIONS_KEY = ['destinations'] as const

/** What the node says about itself: read once, since its capabilities change only when it is replaced. */
export const aboutQuery = (api: ApiClient) => queryOptions({ queryKey: ['about'], queryFn: () => api.about(), staleTime: 10 * 60_000 })

