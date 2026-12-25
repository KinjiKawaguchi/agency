import type { NavCount } from '../shared/lib/navCount'
import type { Reading } from '../reading/reading'
import type { TalkAccess } from './useTalkAccess'

/**
 * The count the チャット entry carries: the new replies of every conversation, as the node counts them (`unread`), added up. The client never counts a reply itself, so a
 * message the owner wrote, a reply read on another device and a held reply are what the node's number says.
 *
 * - still asked (the access, or whether the node keeps read marks): `loading`;
 * - no conversations for this viewer, or a node that keeps no read marks (`conversationUnread` is not listed): `none`, which is not a 0;
 * - a list that failed, a team the node could not read, or a conversation with no number: `unreadable`, since a sum of some of them would look like the real one;
 * - otherwise the sum, which is 0 for no conversation at all.
 */
export function talkEntryCount(access: TalkAccess, marks: Reading<boolean>): NavCount {
  if (access.status === 'loading') return { status: 'loading' }
  if (access.status === 'none') return { status: 'none' }
  if (access.status === 'unknown') return { status: 'unreadable' }
  if (marks.status === 'unreadable') return { status: 'unreadable' }
  if (marks.status !== 'complete') return { status: 'loading' }
  if (!marks.value) return { status: 'none' }
  const { agents, unavailable } = access.list
  if (unavailable.length > 0) return { status: 'unreadable' }
  const counts = agents.map((agent) => agent.unread)
  if (!counts.every((count): count is number => count !== undefined)) return { status: 'unreadable' }
  return { status: 'known', count: counts.reduce((sum, count) => sum + count, 0) }
}
