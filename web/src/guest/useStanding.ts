import { useApi } from '../api/context'
import { meQuery } from '../api/queries'
import { useRead } from '../reading/useRead'
import { guestOf } from './provisional'

/**
 * What the node says the viewer is to it: a member hosted by the node (a guest), anyone else, or not known yet. A read that
 * failed with nothing earlier to go by is `unknown`, and is treated as anyone else: the pages then show their own failures.
 */
export type Standing = { status: 'loading' } | { status: 'unknown' } | { status: 'guest'; member?: string } | { status: 'member' }

export function useStanding(): Standing {
  const me = useRead(meQuery(useApi()))
  // An answer already held stands even when a later read of it fails: it is still `complete`, and only a read with nothing to show is a failure.
  if (me.status === 'complete') {
    const guest = guestOf(me.value)
    return guest === undefined ? { status: 'member' } : { status: 'guest', ...guest }
  }
  // A read started again after a failure stays unreadable until an answer comes (`useReading`): otherwise the pages opened for the failure would be taken away by the
  // read they start, and opened again by the next failure.
  return me.status === 'unreadable' ? { status: 'unknown' } : { status: 'loading' }
}

/** The pages a guest has: their decisions, and their devices. */
const GUEST_PAGES = ['/desk', '/devices', '/settings'] as const

export const isGuestPage = (path: string): boolean => GUEST_PAGES.some((page) => path === page || path.startsWith(`${page}/`))
