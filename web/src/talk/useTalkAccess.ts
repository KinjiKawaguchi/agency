// reading-exception(2027-01-31, #1733): read with the query's own result, not yet through the reading type
import { useQuery } from '@tanstack/react-query'
import { ApiError } from '../api/client'
import { useApi } from '../api/context'
import { aboutQuery, conversationsQuery, meQuery } from '../api/queries'
import { guestOf } from '../guest/provisional'

/**
 * Whether this viewer has conversations with agents to show: the node lists the `agentMessages` capability and answers the list. A node that does not is not
 * asked; a member the node hosts is never asked (the owner's alone); for anyone the node refuses (403, or 404 for what is not theirs) nothing is shown, not even
 * that it exists. While it is read the answer is not known, which is not "no", and a failed read (a node that is down) is `unknown`: the owner does not
 * lose the page in an outage. The read is the page's own (`conversationsQuery`), so opening the page asks nothing again.
 */
export type TalkAccess = { status: 'loading' } | { status: 'none' } | { status: 'unknown'; error: Error } | { status: 'available' }

const isNotTheOwner = (error: unknown): boolean => error instanceof ApiError && (error.status === 403 || error.status === 404)

export function useTalkAccess(): TalkAccess {
  const api = useApi()
  const me = useQuery(meQuery(api))
  const isGuest = me.data !== undefined && guestOf(me.data) !== undefined
  // A member the node hosts is never asked anything of it here, what it says of itself included: nothing below is enabled for them.
  const about = useQuery({ ...aboutQuery(api), enabled: me.data !== undefined && !isGuest })
  const hasConversations = about.data?.capabilities.includes('agentMessages') === true
  const list = useQuery({ ...conversationsQuery(api), enabled: hasConversations })
  if (me.isPending) return { status: 'loading' }
  if (me.data === undefined && me.error !== null) return { status: 'unknown', error: me.error }
  if (isGuest) return { status: 'none' }
  if (about.isPending) return { status: 'loading' }
  if (about.data === undefined && about.error !== null) return { status: 'unknown', error: about.error }
  if (!hasConversations) return { status: 'none' }
  if (list.data !== undefined) return { status: 'available' }
  if (list.isPending) return { status: 'loading' }
  return list.error === null || isNotTheOwner(list.error) ? { status: 'none' } : { status: 'unknown', error: list.error }
}
