import type { DeviceChangeOutcome } from '../api/clientApi'

const text = (value: unknown): string | undefined => (typeof value === 'string' && value !== '' ? value : undefined)

/** The outcomes of a device change this client knows: a new one in the generated type is a compile error here, to be worded. */
const KNOWN_OUTCOMES: Record<DeviceChangeOutcome, true> = { applied: true, delivered: true, pending: true, queued: true }

/** What the node answered to a device change, as far as this client says it: held for the root's owner, or an outcome it does not know. */
export type ChangeAnswer = { status: 'pending' } | { status: 'unknown'; message: string } | { status: 'done' }

/**
 * `pending` is the contract, and the page says it in its own words. The node's `message` is used only for an outcome this
 * client does not know, so that it is not shown as a success; an unknown outcome with no message is taken as done.
 */
export function answerOf(result: unknown): ChangeAnswer {
  const answer = typeof result === 'object' && result !== null ? (result as { outcome?: unknown; message?: unknown }) : {}
  if (answer.outcome === 'pending') return { status: 'pending' }
  const message = text(answer.message)
  if (typeof answer.outcome === 'string' && !Object.hasOwn(KNOWN_OUTCOMES, answer.outcome) && message !== undefined) return { status: 'unknown', message }
  return { status: 'done' }
}
