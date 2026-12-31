import { ApiError } from '@/api/client'
import type { ConversationListAnswer } from '@/api/conversationAnswers'
import { useApi } from '@/api/context'
import { aboutQuery, conversationsQuery, meQuery } from '@/api/queries'
import { guestOf } from '@/entities/viewer/@x/conversation'
import { completeOf, errorOf } from '@/reading/reading'
import { useRead, useReadDetail } from '@/reading/useRead'

/**
 * Whether this viewer has conversations with agents to show: the node lists the `agentMessages` capability and answers the list. A node that does not is not
 * asked; a member the node hosts is never asked (the owner's alone); for anyone the node refuses (403, or 404 for what is not theirs) nothing is shown, not even
 * that it exists. While it is read the answer is not known, which is not "no", and a failed read (a node that is down) is `unknown`: the owner does not
 * lose the page in an outage. The read is the page's own (`conversationsQuery`), so opening the page asks nothing again, and what is `available` holds the list that
 * was read: a screen draws the agents from it, and from nothing else.
 */
export type TalkAccess = { status: 'loading' } | { status: 'none' } | { status: 'unknown'; error: Error } | { status: 'available'; list: ConversationListAnswer }

const isNotTheOwner = (error: unknown): boolean => error instanceof ApiError && (error.status === 403 || error.status === 404)

export function useTalkAccess(options: { pollMs?: number } = {}): TalkAccess {
  const api = useApi()
  const me = useRead(meQuery(api))
  const viewer = completeOf(me)
  const isGuest = viewer !== undefined && guestOf(viewer) !== undefined
  // A member the node hosts is never asked anything of it here, what it says of itself included: nothing below is enabled for them.
  const about = useRead({ ...aboutQuery(api), enabled: viewer !== undefined && !isGuest })
  // A disabled query can still return a cached answer read by another part of the page.
  const hasConversations = viewer !== undefined && !isGuest && completeOf(about)?.capabilities.includes('agentMessages') === true
  const { reading: list, failure } = useReadDetail({ ...conversationsQuery(api), enabled: hasConversations, ...(options.pollMs === undefined ? {} : { refetchInterval: options.pollMs }) })
  if (me.status === 'unreadable') return { status: 'unknown', error: errorOf(me.failures) }
  if (isGuest) return { status: 'none' }
  // While the viewer is being read what the node lists is not asked, and is not known either, which is the same `loading`.
  if (about.status === 'unreadable') return { status: 'unknown', error: errorOf(about.failures) }
  if (about.status !== 'complete') return { status: 'loading' }
  if (!hasConversations) return { status: 'none' }
  if (isNotTheOwner(failure)) return { status: 'none' }
  if (list.status === 'complete') return { status: 'available', list: list.value }
  if (list.status !== 'unreadable') return { status: 'loading' }
  const error = errorOf(list.failures)
  return isNotTheOwner(error) ? { status: 'none' } : { status: 'unknown', error }
}
