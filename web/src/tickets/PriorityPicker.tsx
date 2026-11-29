import { useQuery } from '@tanstack/react-query'
import { useState } from 'react'
import { useApi } from '../api/context'
import type { PriorityChoice } from '../api/clientApi'
import { aboutQuery } from '../api/queries'
import { SignInExpiredError } from '../api/session'
import type { ShownTicket } from '../api/ticketsAnswers'
import { CannotSignError, useSignDecision } from '../device/useDecide'
import { useI18n } from '../i18n'
import '../i18n/areas/tickets'
import { priorityKey } from '../outbox/entry'
import { useOutbox } from '../outbox/OutboxProvider'
import { useToast } from '../shared/Toasts'
import { PRIORITY_CHOICES, priorityAnswer, type TicketScope } from './priorityDecision'

/**
 * Where the owner sets a ticket's priority: only on a ticket that has `prioritizeWith` and only when the node says it takes priorities
 * (the capability `prioritize`); nothing is offered for a ticket whose runtime did not say it can write one, and no target is made up.
 * The pick is signed by this device and kept like any decision (the sending tray), and the ticket shows the new value when the node's
 * answer says it: nothing is drawn before.
 */
export function PriorityPicker({ scope, ticket }: { scope: TicketScope; ticket: ShownTicket }) {
  const { t } = useI18n()
  const api = useApi()
  const about = useQuery(aboutQuery(api))
  const sign = useSignDecision()
  const outbox = useOutbox()
  const toast = useToast()
  const [isSigning, setIsSigning] = useState(false)
  const target = ticket.prioritizeWith
  if (target === undefined || about.data?.capabilities.includes('prioritize') !== true) return null

  const choose = async (choice: PriorityChoice): Promise<void> => {
    setIsSigning(true)
    try {
      const label = t.tickets.priorities[choice]
      const signed = await sign(priorityAnswer(scope, target, choice, ticket.title, label))
      outbox.enqueue({
        kind: 'priority',
        id: signed.envelope.body.id,
        org: scope.org,
        team: scope.team,
        itemKey: priorityKey(scope.org, scope.team, target),
        itemTitle: ticket.title,
        chosenLabel: label,
        text: '',
        draft: { text: '', choice },
        envelope: signed.envelope,
        title: signed.title,
        ...(signed.choiceLabel === undefined ? {} : { choiceLabel: signed.choiceLabel }),
        createdAt: new Date().toISOString(),
        attempts: 0,
        phase: 'sending',
      })
    } catch (failure) {
      toast(failureOfSigning(t, failure), 'error')
    } finally {
      setIsSigning(false)
    }
  }

  return (
    <select className="tk-picker" aria-label={t.tickets.set.label(ticket.title)} value="" disabled={isSigning} onChange={(event) => void choose(event.target.value as PriorityChoice)}>
      <option value="">{t.tickets.set.placeholder}</option>
      {PRIORITY_CHOICES.map((choice) => (
        <option key={choice} value={choice}>{choice === 'none' ? t.tickets.set.clear : t.tickets.priorities[choice]}</option>
      ))}
    </select>
  )
}

function failureOfSigning(t: ReturnType<typeof useI18n>['t'], failure: unknown): string {
  if (failure instanceof SignInExpiredError) return t.app.signInExpired.message
  if (failure instanceof CannotSignError) return failure.reason === 'unsupported' ? t.desk.paper.cannotSign.unsupported : t.desk.paper.cannotSign.prompt
  return t.tickets.set.notSent(failure instanceof Error ? failure.message : String(failure))
}
