import type { PriorityChoice } from '../api/clientApi'
import type { ShownTicket } from '../api/ticketsAnswers'
import { useI18n } from '../i18n'
import '../i18n/areas/tickets'
import { PRIORITY_CHOICES, type TicketScope } from '../units/tabs/tasks/priorityDecision'
import { usePrioritySender } from '../units/tabs/tasks/usePrioritySender'

/**
 * Where the owner sets a ticket's priority on the screen of all the work: only on a ticket that has `prioritizeWith` and only when the node says it takes
 * priorities (`usePrioritySender`); nothing is offered otherwise.
 */
export function PriorityPicker({ scope, ticket }: { scope: TicketScope; ticket: ShownTicket }) {
  const { t } = useI18n()
  const { isAvailable, isSigning, choose } = usePrioritySender(scope, ticket)
  if (!isAvailable) return null
  return (
    <select className="tk-picker" aria-label={t.tickets.set.label(ticket.title)} value="" disabled={isSigning} onChange={(event) => {
        const choice = event.target.value as PriorityChoice
        void choose(choice, t.tickets.priorities[choice])
      }}>
      <option value="">{t.tickets.set.placeholder}</option>
      {PRIORITY_CHOICES.map((choice) => (
        <option key={choice} value={choice}>{choice === 'none' ? t.tickets.set.clear : t.tickets.priorities[choice]}</option>
      ))}
    </select>
  )
}
