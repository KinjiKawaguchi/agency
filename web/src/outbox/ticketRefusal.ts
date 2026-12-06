// What the node's refusal of a new ticket is, for the words the page tells it in (docs/protocol.md, "Creating a ticket").
import type { Refusal } from './priorityRefusal'

/**
 * The refusals of a new ticket the page words itself: the team's harness cannot take one (404: its runtime lists no `createTicket`, or the place is not one it gave),
 * and only the team's owner makes one (403). A 400 (a title or a priority the node cannot take) is shown as the node said it.
 */
export function ticketRefusalOf(status: number | undefined, _reason: string | undefined, _code?: string): Refusal | undefined {
  if (status === 404) return 'harness'
  return status === 403 ? 'owner' : undefined
}
