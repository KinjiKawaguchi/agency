// The queries of a page that loads on demand, with the calls they make: both are fetched with the page, not with the script every page loads. A call added to such a page is added here, and the first script does not grow.
import { queryOptions } from '@tanstack/react-query'
import { membersCalls } from '../calls/members'
import { seatClaimsCalls } from '../calls/seatClaims'
import type { ApiClient } from '../client'
import { POLL_MS } from '../queries'

/** How long between two reads of the claims while the node has its prompt up, so that the screen follows what is done at the node. */
export const PROMPT_POLL_MS = 2_000

/** A seat that was open may be awaiting approval or gone on return. Read it afresh whenever the page opens. */
export const invitationQuery = (api: ApiClient, org: string, seat: string) =>
  queryOptions({
    queryKey: ['invitation', org, seat],
    queryFn: () => api.calls(seatClaimsCalls).claimLinkStatus(org, seat),
    gcTime: 0,
    staleTime: 0,
    refetchInterval: 2 * POLL_MS,
    retry: false,
  })

/** The people who opened a claim link and wait for the owner. Read again while the screen is shown: someone may open a link at any time. Several parts of one screen read them, and one that comes just after the read does not make another. */
export const waitingClaimsQuery = (api: ApiClient) =>
  queryOptions({
    queryKey: ['claims'],
    queryFn: () => api.calls(seatClaimsCalls).waitingClaims(),
    staleTime: PROMPT_POLL_MS,
    refetchInterval: (query) => (query.state.data?.claims.some((claim) => claim.screenPrompt === 'up') ? PROMPT_POLL_MS : 2 * POLL_MS),
  })

/** An org's members, devices, open seats and what waits for the root key: the owner's. */
export const membersQuery = (api: ApiClient, org: string) => queryOptions({ queryKey: ['members', org], queryFn: () => api.calls(membersCalls).orgMembers(org), staleTime: 2 * POLL_MS })
