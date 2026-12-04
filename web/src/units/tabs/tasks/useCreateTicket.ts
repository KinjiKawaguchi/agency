// reading-exception(2027-01-31, #1733): read with the query's own result, not yet through the reading type
import { useQuery } from '@tanstack/react-query'
import { useCallback } from 'react'
import { useApi } from '../../../api/context'
import { aboutQuery } from '../../../api/queries'
import { useSignDecision } from '../../../device/useDecide'
import { ticketKey } from '../../../outbox/entry'
import { useOutbox } from '../../../outbox/OutboxProvider'
import { createTicketAnswer, type NewTicketPriority } from './createTicket'
import type { TicketScope } from './priorityDecision'

/** What a new ticket is asked with: where (the node's `createWith`), the title the owner typed, and a priority when the owner chose one (with its words, for the tray). */
export interface NewTicket {
  scope: TicketScope
  place: string
  title: string
  priority?: { choice: NewTicketPriority; label: string }
}

/**
 * Making a ticket as a decision of the owner: signed by this device and kept like any decision (the sending tray), and told in the log once the node has it.
 * It is offered only where the node lists the capability `createTicket` (`isAvailable`), and a caller offers it only for a place the node gave. A failure of signing
 * is thrown to the caller, which keeps what was typed.
 */
export function useCreateTicket(): { isAvailable: boolean; create: (ticket: NewTicket) => Promise<string> } {
  const api = useApi()
  const about = useQuery(aboutQuery(api))
  const sign = useSignDecision()
  const outbox = useOutbox()
  const create = useCallback(
    async ({ scope, place, title, priority }: NewTicket): Promise<string> => {
      const signed = await sign(createTicketAnswer(scope, place, title, priority?.choice, priority?.label))
      const id = signed.envelope.body.id
      outbox.enqueue({
        kind: 'ticket',
        id,
        org: scope.org,
        team: scope.team,
        itemKey: ticketKey(scope.org, scope.team, id),
        itemTitle: signed.title,
        ...(priority === undefined ? {} : { chosenLabel: priority.label }),
        text: signed.envelope.body.payload.text,
        draft: { text: signed.envelope.body.payload.text, choice: priority?.choice ?? null },
        envelope: signed.envelope,
        title: signed.title,
        ...(signed.choiceLabel === undefined ? {} : { choiceLabel: signed.choiceLabel }),
        createdAt: new Date().toISOString(),
        attempts: 0,
        phase: 'sending',
      })
      return id
    },
    [sign, outbox],
  )
  return { isAvailable: about.data?.capabilities.includes('createTicket') === true, create }
}
