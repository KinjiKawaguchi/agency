import type { WaitingClaim } from '@/api/calls/seatClaims'
import { useApi } from '@/api/context'
import { waitingClaimsQuery } from '@/api/lazyQueries/members'
import { meQuery, POLL_MS } from '@/api/queries'
import { guestOf } from '@/guest/provisional'
import { completeOf, errorOf } from '@/reading/reading'
import { useCapability } from '@/reading/useCapability'
import { isNotTheOwner } from '@/reading/useOwnerAccess'
import { useRead, useReadDetail } from '@/reading/useRead'

/**
 * The people who wait for this owner's approval. A claim is kept where the org's root key is, so the node is asked only where it says that it holds one, and never for a member it hosts. `none` is
 * a viewer or a node that has no such list, and `unread` a list that could not be read, which is not an empty one.
 */
export type WaitingClaims = { status: 'loading' | 'none' } | { status: 'unread'; error: Error } | { status: 'read'; claims: readonly WaitingClaim[] }

interface Follow {
  /** Who goes on asking while it is open: the page that shows them, more often while the node asks its owner, or the menu, once a minute. Anything else takes what is read. */
  as?: 'page' | 'menu'
}

export function useWaitingClaims({ as }: Follow = {}): WaitingClaims {
  const api = useApi()
  const me = useRead(meQuery(api))
  const viewer = completeOf(me)
  const holdsRoot = viewer !== undefined && guestOf(viewer) === undefined && viewer.orgs.some((org) => org.isRoot === true)
  const capability = useCapability('members', { enabled: holdsRoot })
  const query = waitingClaimsQuery(api)
  // A detail that opens on a failed read must keep its retry button until the owner retries or the next poll succeeds.
  const { reading, failure } = useReadDetail({ ...query, retryOnMount: false, enabled: holdsRoot && completeOf(capability) === true, refetchInterval: as === 'page' ? query.refetchInterval : as === 'menu' && 2 * POLL_MS })
  if (me.status === 'unreadable') return { status: 'unread', error: errorOf(me.failures) }
  if (viewer === undefined) return { status: 'loading' }
  if (!holdsRoot || completeOf(capability) === false || isNotTheOwner(failure)) return { status: 'none' }
  if (capability.status === 'unreadable') return { status: 'unread', error: errorOf(capability.failures) }
  if (reading.status === 'unreadable') return { status: 'unread', error: errorOf(reading.failures) }
  if (reading.status !== 'complete') return { status: 'loading' }
  const claims = reading.value.claims.filter((claim) => viewer.orgs.some((org) => org.id === claim.org && org.isRoot === true))
  return { status: 'read', claims: claims.length === reading.value.claims.length ? reading.value.claims : claims }
}
