import { queryOptions } from '@tanstack/react-query'
import { convergenceCalls, type OrgConvergence } from '@/api/calls/convergence'
import { useApi } from '@/api/context'
import type { ApiClient } from '@/api/client'
import { meQuery } from '@/api/queries'
import { guestOf, isNotTheOwner } from '@/entities/viewer/@x/node/node-behind'
import { completeOf, useCapability, useRead, useReadParts } from '@/shared/reading'

/** The home node asks every other node of the org for each answer, and a node counts as late after ten minutes: nothing is gained by asking more often. */
const AGAIN_MS = 5 * 60_000

const convergenceQuery = (api: ApiClient, org: string) =>
  queryOptions({
    queryKey: ['convergence', org],
    queryFn: () => api.calls(convergenceCalls).orgConvergence(org),
    staleTime: AGAIN_MS / 2,
    refetchInterval: (query) => (isNotTheOwner(query.state.error) ? false : AGAIN_MS),
  })

/** A node that has not taken the newest changes of an org for longer than the home node allows. */
export interface NodeBehind {
  key: string
  name: string
  /** Since when, where the home node says it. */
  since: string | undefined
  held: number
  newest: number
}

/** The nodes of an answer that the home node calls late. One that could not be read, or is only just behind, is not among them. */
export const nodesBehindIn = ({ org, newest, nodes }: OrgConvergence, orgLabel?: string): NodeBehind[] =>
  nodes.flatMap((one) => (one.state === 'read' && one.isLate ? [{ key: `${org}/${one.node.origin}`, name: orgLabel === undefined ? one.node.label : `${orgLabel} / ${one.node.label}`, since: one.behindSince, held: one.version, newest: newest.version }] : []))

/**
 * The late nodes of the viewer's orgs, or of `only` one. Only the owner of the home node may read this: a member it hosts, and a node that does not offer it, are not asked. None while it
 * is not known.
 */
export function useNodesBehind(only?: string): readonly NodeBehind[] {
  const api = useApi()
  const me = completeOf(useRead(meQuery(api)))
  const mayAsk = me !== undefined && guestOf(me) === undefined
  const isOffered = completeOf(useCapability('convergence', { enabled: mayAsk })) === true
  const orgs = mayAsk && isOffered ? me.orgs : []
  const asked = orgs.filter((org) => only === undefined || org.id === only)
  const parts = useReadParts(asked.map((org) => convergenceQuery(api, org.id)))
  return parts.flatMap(({ reading }, place) => {
    const answer = completeOf(reading)
    return answer === undefined ? [] : nodesBehindIn(answer, only === undefined && orgs.length > 1 ? asked[place]?.label : undefined)
  })
}
