import type { ReasonCode } from '../api/clientApi'

/** The codes of the protocol's list (docs/protocol.md, "Reason codes") that a client says in its own words: all but `unknown`, which stands for a code it does not know. */
export type KnownReasonCode = Exclude<ReasonCode, 'unknown'>

// A record, so that a code added to the list is a type error here until it is listed.
const KNOWN: Readonly<Record<KnownReasonCode, true>> = { couldNotReach: true, refused: true, notServed: true, badAnswer: true, notAsked: true }

/**
 * The code a node gave next to a reason, read from an answer: none when the node gave none (an older node, or a reason that is not about another node), `unknown` for a code this
 * client does not know (a newer node's), and the code otherwise. A client draws the node's text when there is no code or it is `unknown`, and says the code in its own words when it knows it.
 */
export const readReasonCode = (given: unknown): ReasonCode | undefined => (typeof given !== 'string' ? undefined : (knownReasonCode(given) ?? 'unknown'))

/** The code if this client knows it; none for `unknown`, for a code a newer node gives, and for none given. */
export const knownReasonCode = (given: string | undefined): KnownReasonCode | undefined => (given !== undefined && Object.hasOwn(KNOWN, given) ? (given as KnownReasonCode) : undefined)
