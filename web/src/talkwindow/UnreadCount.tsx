import type { ShownAgent } from '../api/conversationAnswers'
import { useI18n } from '../i18n'

/** A count above this is drawn as "99+"; its name keeps the exact number. */
const MOST_SHOWN = 99

/** The replies of the conversation not read yet, as the node counts them: nothing when it does not count them or there are none. */
export function UnreadCount({ agent }: { agent: ShownAgent | undefined }) {
  const { t, fmt } = useI18n()
  const unread = agent?.unread !== undefined && agent.unread > 0 ? agent.unread : undefined
  if (unread === undefined) return null
  return (
    <>
      <span className="tw-count" aria-hidden="true">{unread > MOST_SHOWN ? `${fmt.integer(MOST_SHOWN)}+` : fmt.integer(unread)}</span>{' '}
      <span className="sr-only">{t.desk.inbox.card.newReplies(unread)}</span>
    </>
  )
}
