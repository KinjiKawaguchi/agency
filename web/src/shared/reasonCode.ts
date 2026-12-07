import type { ReasonCode } from '../api/clientApi'

/** The codes of the protocol's list (docs/protocol.md, "Reason codes") that a client says in its own words: all but `unknown`, which stands for a code it does not know. */
export type KnownReasonCode = Exclude<ReasonCode, 'unknown'>

// A record, so that a code added to the list is a type error here until it is listed.
const KNOWN: Readonly<Record<KnownReasonCode, true>> = { couldNotReach: true, refused: true, notServed: true, badAnswer: true, notAsked: true }

/** The code if this client knows it; none for `unknown`, for a code a newer node gives, and for none given. */
export const knownReasonCode = (given: string | undefined): KnownReasonCode | undefined => (given !== undefined && Object.hasOwn(KNOWN, given) ? (given as KnownReasonCode) : undefined)
