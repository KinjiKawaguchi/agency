import type { WaitingClaim } from '@/api/calls/seatClaims'
import { useApi } from '@/api/context'
import { waitingClaimsQuery } from '@/api/lazyQueries/members'
import { useRead } from '@/reading/useRead'
import { useMembersAccess } from '../members/useMembersAccess'

/**
 * The people who wait for this owner's approval, in the orgs whose people the owner can read. The node is asked only for an owner it has answered about the people of an org, so nobody else
 * asks. They are read as the page is opened and as it is refreshed; only a page that shows them (`isFollowed`) goes on asking while it is open. `unread` is a list that could not be read: the members page says so, with the way to read it again.
 */
export type WaitingClaims = { status: 'loading' | 'none' | 'unread' } | { status: 'read'; claims: readonly WaitingClaim[] }

export function useWaitingClaims({ isFollowed = false } = {}): WaitingClaims {
  const api = useApi()
  const access = useMembersAccess()
  const isOwner = access.status === 'available'
  const query = waitingClaimsQuery(api)
  const claims = useRead({ ...query, enabled: isOwner, refetchInterval: isFollowed && query.refetchInterval })
  if (!isOwner) return { status: access.status === 'loading' ? 'loading' : 'none' }
  if (claims.status === 'unreadable') return { status: 'unread' }
  if (claims.status !== 'complete') return { status: 'loading' }
  return { status: 'read', claims: claims.value.claims.filter((claim) => access.orgs.includes(claim.org)) }
}
