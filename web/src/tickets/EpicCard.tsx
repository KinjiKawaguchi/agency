import type { ShownEpic } from '../api/ticketsAnswers'
import { useI18n } from '../i18n'
import { progressOf } from '../units/tabs/tasks/order'
import { PriorityPicker } from './PriorityPicker'
import type { TicketScope } from '../units/tabs/tasks/priorityDecision'
import { PriorityBadge, TicketRow } from './TicketRow'
import '../i18n/areas/tickets'

/** An epic, how many of its children are done, and every child, open and closed, in the order the node gave. */
export function EpicCard({ epic, scope }: { epic: ShownEpic; scope: TicketScope }) {
  const { t } = useI18n()
  const { done, total } = progressOf(epic)
  return (
    <article className="card tk-epic">
      <header className="tk-line">
        <h3 className="tk-title">{epic.title}</h3>
        <span className="muted tk-ref">{epic.ref}</span>
        <PriorityBadge ticket={epic} />
        <PriorityPicker scope={scope} ticket={epic} />
      </header>
      <p className="muted tk-line">
        <span>{t.tickets.progress(done, total)}</span>
        {epic.team === undefined ? null : <span>{t.tickets.team(epic.team)}</span>}
        <span>{t.tickets.status[epic.status]}</span>
      </p>
      {total === 0 ? (
        <p className="muted">{t.tickets.noChildren}</p>
      ) : (
        <ul className="tk-children">
          {epic.children.map((child) => (
            <TicketRow key={child.ref} ticket={child} scope={scope} />
          ))}
        </ul>
      )}
    </article>
  )
}
