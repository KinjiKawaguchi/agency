// reading-exception(2027-01-31, #1733): read with the query's own result, not yet through the reading type
import { useQuery } from '@tanstack/react-query'
import { useState } from 'react'
import type { PriorityChoice } from '../../../api/clientApi'
import { useApi } from '../../../api/context'
import { aboutQuery } from '../../../api/queries'
import { SignInExpiredError } from '../../../api/session'
import type { ShownTicket } from '../../../api/ticketsAnswers'
import { CannotSignError, useSignDecision } from '../../../device/useDecide'
import { useI18n } from '../../../i18n'
import '../../../i18n/areas/tickets'
import { priorityKey } from '../../../outbox/entry'
import { useOutbox } from '../../../outbox/OutboxProvider'
import { useToast } from '../../../shared/Toasts'
import { priorityAnswer, type TicketScope } from './priorityDecision'

/** The words of a failure to sign or to keep a decision, for the toast that says it. */
export function failureOfSigning(t: ReturnType<typeof useI18n>['t'], failure: unknown): string {
  if (failure instanceof SignInExpiredError) return t.app.signInExpired.message
  if (failure instanceof CannotSignError) return failure.reason === 'unsupported' ? t.desk.paper.cannotSign.unsupported : t.desk.paper.cannotSign.prompt
  return t.tickets.set.notSent
}

/**
 * Setting a ticket's priority from a screen: only on a ticket that has `prioritizeWith` and only when the node says it takes priorities (the capability `prioritize`);
 * nothing is offered for a ticket whose runtime did not say it can write one, and no target is made up. The pick is signed by this device and kept like any
 * decision (the sending tray); the ticket shows the new value when the node's answer says it, never before.
 */
export function usePrioritySender(scope: TicketScope, ticket: ShownTicket): { isAvailable: boolean; isKnown: boolean; isSigning: boolean; choose: (choice: PriorityChoice, label: string) => Promise<void> } {
  const { t } = useI18n()
  const api = useApi()
  const about = useQuery(aboutQuery(api))
  const sign = useSignDecision()
  const outbox = useOutbox()
  const toast = useToast()
  const [isSigning, setIsSigning] = useState(false)
  const target = ticket.prioritizeWith
  const isAvailable = target !== undefined && about.data?.capabilities.includes('prioritize') === true
  // Whether it is known that the priority cannot be set from here: a task the board gave no place for never can be, and for any other it is the node's answer about its capabilities that says; until that has come (or when it cannot be read) nothing is known.
  const isKnown = target === undefined || about.data !== undefined
  const choose = async (choice: PriorityChoice, label: string): Promise<void> => {
    if (target === undefined) return
    setIsSigning(true)
    try {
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
  return { isAvailable, isKnown, isSigning, choose }
}
