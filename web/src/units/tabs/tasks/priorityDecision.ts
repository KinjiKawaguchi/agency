// What the owner's pick of a priority is as a decision (docs/protocol.md, "Setting a ticket's priority"): the answer the device signs, and how the
// node's refusal of it is told. The ticket's `prioritizeWith` is the target, given by the node; nothing here derives one.
import type { DecisionAnswer, PriorityChoice } from '../../../api/clientApi'

/** The org and the org team that answers for a ticket: the team a priority decision goes to, since its runtime writes the board. */
export interface TicketScope {
  org: string
  team: string
}

/** The picks the owner is offered, in the order they are listed. */
export const PRIORITY_CHOICES: readonly PriorityChoice[] = ['highest', 'high', 'medium', 'low', 'deferred', 'none']

/** The decision to give `target` the priority `choice`, with `title` and `label` as the node keeps them in its log. */
export function priorityAnswer(scope: TicketScope, target: string, choice: PriorityChoice, title: string, label: string): DecisionAnswer {
  return { org: scope.org, team: scope.team, answerWith: { kind: 'prioritize', target }, title, text: '', choice, choiceLabel: label }
}
