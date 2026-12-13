import type { ChangeAnswer } from '../rootchange/changes'

/** What one org's removal came to. */
export type RemovalStep =
  /** The node answered: `isDelivered` when it only handed the change on to the root key's node. */
  | { kind: 'taken'; org: string; answer: ChangeAnswer; isDelivered: boolean }
  /** The change was sent and no answer says what became of it: it may have been written. */
  | { kind: 'notKnown'; org: string }
  /** The change was not taken: it was not sent, or the node refused it. */
  | { kind: 'failed'; org: string; failure: unknown }

/** What a removal came to, from the steps and the list read again afterwards. */
export interface RemovalOutcome {
  /** The orgs whose list read again no longer has the device. */
  removedFrom: readonly string[]
  /** An org whose list still has the device, after a change its node took (or that its node only handed on, when the list could not be read). */
  isHandedOn: boolean
  /** A change that may have been written whose result neither the node nor the list says. */
  isNotKnown: boolean
  /** A change the root key's node holds for its signature, in an org that still lists the device. */
  isPendingRoot: boolean
  /** The node's own words for an outcome this client does not know, in an org that still lists the device. */
  messages: readonly string[]
  /** The first change that was not taken. */
  failed: Extract<RemovalStep, { kind: 'failed' }> | undefined
}

/** Whether a step may have changed the node's list: something was sent and not refused. */
export const mayHaveBeenWritten = (step: RemovalStep): boolean => step.kind !== 'failed'

/**
 * What a removal came to, said from the device list read after it (`listedAfter`: the orgs that still list the device; none known when it could not be read). A device is
 * removed from an org only when that list no longer has it, whatever the answer was. When the list could not be read, a change the node applied, or one whose answer did not
 * come, is not known: only a change the node said it handed on, or holds for the root, is said as such.
 */
export function removalOutcomeOf(steps: readonly RemovalStep[], listedAfter: readonly string[] | undefined): RemovalOutcome {
  const isListed = (org: string): boolean => listedAfter === undefined || listedAfter.includes(org)
  const sent = steps.filter(mayHaveBeenWritten)
  const open = sent.filter(({ org }) => isListed(org))
  const taken = open.flatMap((step) => (step.kind === 'taken' ? [step] : []))
  const done = taken.filter(({ answer }) => answer.status === 'done')
  return {
    removedFrom: sent.filter(({ org }) => !isListed(org)).map(({ org }) => org),
    isHandedOn: done.some(({ isDelivered }) => listedAfter !== undefined || isDelivered),
    isNotKnown: open.some((step) => step.kind === 'notKnown') || (listedAfter === undefined && done.some(({ isDelivered }) => !isDelivered)),
    isPendingRoot: taken.some(({ answer }) => answer.status === 'pending'),
    messages: [...new Set(taken.flatMap(({ answer }) => (answer.status === 'unknown' ? [answer.message] : [])))],
    failed: steps.flatMap((step) => (step.kind === 'failed' ? [step] : []))[0],
  }
}
