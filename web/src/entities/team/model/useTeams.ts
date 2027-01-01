// The teams of the viewer as the screens show them: what the node says of each, with every request in the group that the viewer has just moved it to, and without those that were decided
// here and that the node has not finished with. Every list and count of requests is made of these, so that all of them say the same at any moment.

import { skipToken, useQueries, useQuery } from '@tanstack/react-query'
import type { Me, OrgRef, TeamRef } from '@/api/clientApi'
import { useApi } from '@/api/context'
import { FAILING_FROM, meQuery, TEAM_FAILING_KEY, teamQuery, type TeamResult, type TeamState } from '@/api/queries'
import { withMoves, type Move } from '@/api/moves'
import { named, withoutDecided, type Team } from '@/api/teams'
import { useOutbox, type Outbox } from '@/entities/outbox/@x/team'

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
  /** The authorized snapshots before hiding sends kept here, each request in its group of the moment. Used for display only. */
  reported: readonly Team[]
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

/**
 * Whether the teams may be shown to this viewer: once the outbox knows what it keeps for them too, which can be a moment later than the page knows the viewer. Before that, a
 * request that was answered here would be offered for a decision again. Nothing that is read waits for it.
 */
const isOutboxRead = (me: Me | undefined, { isReadFor }: Pick<Outbox, 'isReadFor'>): boolean => me === undefined || isReadFor(me.account.id)

/** The viewer and every team they can reach, loaded together. A team that could not be read is left out and named in `error`. */
export function useTeams(): Teams {
  const api = useApi()
  const outbox = useOutbox()
  const { hiddenKeys, moves } = outbox
  const me = useQuery(meQuery(api))
  const canShow = isOutboxRead(me.data, outbox)
  const refs = (me.data?.orgs ?? [] /* stand-in-ok(routing): the list of team reads to make once the viewer is read; the loading flag of the hook says they are not there yet */).flatMap((org) => org.teams.map((team) => ({ org: org.id, team: team.id, label: team.label })))
  const results = useQueries({ queries: refs.map(({ org, team }) => teamQuery(api, org, team)) })
  const failed = results.find((result) => result.data?.status === 'failed')?.data
  const failing = useQueries({ queries: refs.map(({ org, team }) => ({ queryKey: [...TEAM_FAILING_KEY, org, team], queryFn: skipToken, staleTime: Infinity })) })
  const isLoading = me.isPending || !canShow || results.some((result) => result.isPending)
  const error = me.error ?? results.find((result) => result.error !== null)?.error ?? (failed?.status === 'failed' ? failed.error : null)
  const reported = !canShow ? [] : results.flatMap((result, index) => {
    const ref = refs[index]
    return ref !== undefined && result.data?.status === 'ready' ? [named(withMoves(result.data.team, result.data.began, moves), ref.label)] : []
  })
  return {
    me: me.data,
    // The viewer's read, or a team's, that has failed more than once and is still being tried again: said while the tries go on, so that waiting is not the only thing shown for half a minute.
    failing: (me.failureCount > FAILING_FROM ? me.failureReason : null) ?? failingOf(failing),
    // What the owner decided and the node has not finished with is not waiting on anyone: it is off the pile, and off every count.
    teams: reported.map((team) => withoutDecided(team, hiddenKeys)),
    reported,
    isLoading,
    error,
    unreadTeams: results.flatMap((result, index) => {
      const ref = refs[index]
      // A team's read never throws but for a cancel: what failed is its answer.
      return ref !== undefined && result.data?.status === 'failed' ? [{ ...ref, failure: { error: result.data.error, at: result.data.at } }] : []
    }),
    listError: me.error ?? (reported.length > 0 ? null : error),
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

function statesOf(me: Me | undefined, results: ReadonlyArray<{ data: TeamResult | undefined; error: Error | null }>, decided: ReadonlySet<string>, moves: readonly Move[]): readonly OrgStates[] {
  const refs = refsOf(me)
  const stateOf = (org: string, team: string, label: string): TeamState => {
    const result = results[refs.findIndex((ref) => ref.org === org && ref.team === team)]
    // What the owner decided and the node has not finished with is not waiting on anyone: every reading of the teams leaves it out.
    if (result?.data?.status === 'ready') return { ...result.data, team: named(withoutDecided(withMoves(result.data.team, result.data.began, moves), decided), label) }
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
  const outbox = useOutbox()
  const { hiddenKeys, moves } = outbox
  const results = useQueries({ queries: refsOf(me.data).map(({ org, team }) => ({ ...teamQuery(api, org, team), refetchIntervalInBackground: inBackground })) })
  return { me: me.data, orgs: statesOf(me.data, isOutboxRead(me.data, outbox) ? results : [], hiddenKeys, moves), error: me.error }
}
