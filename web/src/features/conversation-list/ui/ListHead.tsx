import type { ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import type { ShownAgent } from '@/api/conversationAnswers'
import { countsOf } from '../model/agentFilter'
import '@/i18n/areas/core'
import '@/i18n/areas/talk'

/** The heading's row: the heading, what is counted, the filter, and what the page puts at its end. */
export function ListHead({ title, children, end }: { title: ReactNode; children?: ReactNode; end: ReactNode }) {
  return (
    <div className="talk-list-head">
      {title}
      <div className="talk-list-head-end">
        {children}
        {end}
      </div>
    </div>
  )
}

/** What is counted, as an icon and a number: the agents shown, the new replies of the whole list, and the conversations that wait for a reply. */
export function Counts({ shown, unread }: { shown: readonly ShownAgent[]; /** As the node counts them (`totalUnread`). */ unread: number | undefined }) {
  const { t, fmt } = useI18n()
  const words = t.talk.head
  const counts = countsOf(shown)
  return (
    <ul className="talk-counts">
      <li title={words.agents(counts.agents, fmt.integer(counts.agents))}>
        <Icon name="agent" />
        <span aria-hidden="true">{fmt.integer(counts.agents)}</span>
        <span className="sr-only">{words.agents(counts.agents, fmt.integer(counts.agents))}</span>
      </li>
      {unread === undefined || unread === 0 ? null : (
        <li title={t.desk.inbox.card.newReplies(unread)}>
          <Icon name="chat" />
          <i className="talk-dot" aria-hidden="true" />
          <span aria-hidden="true">{fmt.integer(unread)}</span>
          <span className="sr-only">{t.desk.inbox.card.newReplies(unread)}</span>
        </li>
      )}
      <li title={words.waiting(counts.waiting, fmt.integer(counts.waiting))}>
        <Icon name="clock" />
        <span aria-hidden="true">{fmt.integer(counts.waiting)}</span>
        <span className="sr-only">{words.waiting(counts.waiting, fmt.integer(counts.waiting))}</span>
      </li>
    </ul>
  )
}
