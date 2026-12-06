import type { ShownPriority, ShownTicket } from '../api/ticketsAnswers'
import { useI18n } from '../i18n'
import { sourceOf } from '../units/tabs/tasks/order'
import '../i18n/areas/tickets'
import { PriorityPicker } from './PriorityPicker'
import type { TicketScope } from '../units/tabs/tasks/priorityDecision'

/** A ticket's priority as the screen says it: its own, its epic's, or none, and whether that means it is not handed out. */
export function PriorityBadge({ ticket }: { ticket: ShownTicket }) {
  const { t } = useI18n()
  const shown: ShownPriority | 'none' = ticket.effectivePriority ?? 'none'
  const name = t.tickets.priorities[shown]
  const source = sourceOf(ticket)
  const isHandedOut = shown !== 'deferred' && shown !== 'none'
  return (
    <span className={`tk-priority tk-priority-${shown}`}>
      {source === 'epic' ? t.tickets.fromEpic(name) : name}
      {isHandedOut ? null : <span className="muted"> · {t.tickets.notHandedOut}</span>}
    </span>
  )
}

/** What a ticket is and how far it is: its title, reference, board Team, holder, status, points, and open pull requests. */
export function TicketRow({ ticket, scope }: { ticket: ShownTicket; scope: TicketScope }) {
  const { t } = useI18n()
  return (
    <li className="tk-ticket">
      <div className="tk-line">
        <span className="tk-title">{ticket.title}</span>
        <span className="muted tk-ref">{ticket.ref}</span>
        <PriorityBadge ticket={ticket} />
        <PriorityPicker scope={scope} ticket={ticket} />
      </div>
      <div className="tk-line muted">
        <span>{t.tickets.status[ticket.status]}</span>
        {ticket.team === undefined ? null : <span>{t.tickets.team(ticket.team)}</span>}
        <span>{ticket.assignee === undefined ? t.tickets.unheld : t.tickets.heldBy(ticket.assignee)}</span>
        {ticket.points === undefined ? null : <span>{t.tickets.points(ticket.points)}</span>}
      </div>
      {ticket.pullRequests.length === 0 ? null : (
        <ul className="tk-prs" aria-label={t.tickets.pullRequests}>
          {ticket.pullRequests.map((pull) => (
            <li key={`${pull.repo}#${pull.number}`}>
              <span className="tk-ref">{`${pull.repo}#${pull.number}`}</span> {pull.title}
            </li>
          ))}
        </ul>
      )}
    </li>
  )
}
