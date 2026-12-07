import type { RefusalCode } from '../api/clientApi'

/**
 * The codes of the protocol's list (docs/protocol.md, "Refusals") that a client says in its own words: all but `invalid` and `conflict`, which are the codes of a 400 and a 409 that have no
 * reason of their own, so that the node's sentence is the only reason there is and is quoted.
 */
export type KnownRefusalCode = Exclude<RefusalCode, 'invalid' | 'conflict'>

// A record, so that a code added to the list is a type error here until it is listed (and the words of the catalog, which are a record of the same codes, until it has some).
const KNOWN: Readonly<Record<KnownRefusalCode, true>> = {
  envelopeElsewhere: true,
  envelopeExpired: true,
  envelopeBeforeTeamHere: true,
  newerDecisionApplied: true,
  numberDateOutOfRange: true,
  budgetAboveLimit: true,
  observationsFull: true,
  budgetAlreadySet: true,
  budgetNotSet: true,
  kpiExists: true,
  kpiUnchanged: true,
  kpiStillAimed: true,
  kpiStillTargeted: true,
  kpiUnlisted: true,
  planMissing: true,
  aimMissing: true,
  aimExists: true,
  aimsFull: true,
  targetExists: true,
  targetsFull: true,
  targetMissing: true,
  deviceKeyRevoked: true,
  teamMovedAway: true,
}

/** The code if this client has words for it; none for `invalid` and `conflict`, for a code a newer node gives, and for none given. */
export const knownRefusalCode = (given: string | undefined): KnownRefusalCode | undefined => (given !== undefined && Object.hasOwn(KNOWN, given) ? (given as KnownRefusalCode) : undefined)
