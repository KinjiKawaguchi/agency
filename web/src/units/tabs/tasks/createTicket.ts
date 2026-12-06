// What the owner's request to make a ticket is as a decision (docs/protocol.md, "Creating a ticket"): the answer the device signs, and what a title may be.
// The place the ticket is made at (`createWith` of an epic, or of the team's tickets) is given by the node; nothing here derives one.
import type { DecisionAnswer, PriorityChoice } from '../../../api/clientApi'
import { printable } from '../../../shared/printable'
import type { TicketScope } from './priorityDecision'

/** The longest title the node takes, in characters (a ticket's `title` is at most this), counted once trimmed. */
export const TITLE_MOST = 200

/** The priorities a new ticket may be given: the five words. `none` is no choice here: a new ticket has no priority to clear. */
export type NewTicketPriority = Exclude<PriorityChoice, 'none'>
export const NEW_TICKET_PRIORITIES: readonly NewTicketPriority[] = ['highest', 'high', 'medium', 'low', 'deferred']

/** Why a title cannot be sent: none is written, it is longer than the node takes, or it holds a line break or a character that hides or reorders text. */
export type TitleProblem = 'empty' | 'long' | 'hidden'

/** The title as it is sent: trimmed, as the node trims it. */
export const titleOf = (typed: string): string => typed.trim()

export function titleProblem(typed: string): TitleProblem | undefined {
  const title = titleOf(typed)
  if (title === '') return 'empty'
  if ([...title].length > TITLE_MOST) return 'long'
  // `printable` makes each hidden character `?` (a line break and a tab among them): a title it changes holds one.
  return printable(title) === title ? undefined : 'hidden'
}

/**
 * The decision to make a ticket at `place` (the `createWith` the node gave) titled `typed`, with `priority` when the owner chose one. The title is the envelope's text and
 * the priority its choice; the node keeps the title in its log as it keeps a request's.
 */
export function createTicketAnswer(scope: TicketScope, place: string, typed: string, priority: NewTicketPriority | undefined, priorityLabel: string | undefined): DecisionAnswer {
  const title = titleOf(typed)
  return {
    org: scope.org,
    team: scope.team,
    answerWith: { kind: 'createTicket', target: place },
    title,
    text: title,
    ...(priority === undefined ? {} : { choice: priority }),
    ...(priority === undefined || priorityLabel === undefined ? {} : { choiceLabel: priorityLabel }),
  }
}
