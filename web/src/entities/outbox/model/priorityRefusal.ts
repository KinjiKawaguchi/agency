// What the node's refusal of a priority decision is, for the words the page tells it in (docs/protocol.md, "Setting a ticket's priority").

/** Which of the node's refusals a failed priority decision is, when it is one the page has words for. */
export type Refusal = 'harness' | 'owner' | 'newer'

/**
 * The refusals of a priority the page words itself: the team's harness cannot take one (404), only the team's owner may set one (403), and a
 * newer decision for the ticket was already applied (400: the code `newerDecisionApplied`, and for a node that gives no code the words of docs/protocol.md; any other 400 is shown as the node said it).
 */
export function refusalOf(status: number | undefined, reason: string | undefined, code?: string): Refusal | undefined {
  if (status === 404) return 'harness'
  if (status === 403) return 'owner'
  if (status !== 400) return undefined
  // A node that gives a code says which refusal it is by the code; its sentence is then not read.
  const isNewer = code === undefined ? reason?.includes('newer decision') === true : code === 'newerDecisionApplied'
  return isNewer ? 'newer' : undefined
}
