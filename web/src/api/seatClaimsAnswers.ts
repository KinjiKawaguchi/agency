// The answers of the owner's side of a seat's claim (docs/protocol.md, "Claim link"), read before a screen sees them. A claim's id is what a confirm is sent to, and its
// pairing code is compared by eye and sent back, so an answer that does not hold them as they should be is refused whole.
import type { ClaimLink, ClaimLinkStatus, ClaimList, Confirmation, WaitingClaim } from './calls/seatClaims'
import { MalformedAnswer } from './malformedAnswer'
import { flag, list, maybe, obj, reading, text, word, type Shape } from './shape'

const MOST_LINK = 2048

/** Only the state and its deadline can enter the cache. An unknown state or a missing deadline never means the seat is free to invite. */
export function readClaimLinkStatus(raw: unknown): ClaimLinkStatus {
  const bad = () => new MalformedAnswer('claim link status')
  if (typeof raw !== 'object' || raw === null || Array.isArray(raw)) throw bad()
  const { state, until } = raw as Record<string, unknown>
  if (Object.keys(raw).some((key) => key !== 'state' && key !== 'until')) throw bad()
  if (state === 'none' && until === undefined) return { state }
  if (state === 'ended' && until === undefined) return { state }
  if (state !== 'waiting' && state !== 'used' && state !== 'ended') throw bad()
  if (typeof until !== 'string' || !/^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?Z$/.test(until)) throw bad()
  const time = new Date(until)
  if (Number.isNaN(time.getTime()) || time.toISOString().slice(0, 19) !== until.slice(0, 19)) throw bad()
  return { state, until }
}

const claimShape = obj<WaitingClaim>({ id: text, org: text, seat: text, seatLabel: text, deviceLabel: text, pairingCode: text, redeemedAt: text,
  screenPrompt: maybe(word<NonNullable<WaitingClaim['screenPrompt']>>()) })
const claimList = reading<ClaimList>(obj<ClaimList>({ claims: list<WaitingClaim>(claimShape) }), 'claims')
const claimLink = reading<ClaimLink>(obj<ClaimLink>({ link: text, email: text, localOnly: flag }) as Shape<ClaimLink>, 'claim link')

export function readClaimList(raw: unknown): ClaimList {
  const answer = claimList(raw)
  for (const claim of answer.claims) {
    if (claim.id !== `${claim.org}.${claim.seat}` || claim.pairingCode === '') throw new MalformedAnswer('claims.id')
  }
  return answer
}

/** A link is copied as it is, so one that is not an address, or past its bound, is refused whole, never cut. */
export function readClaimLink(raw: unknown): ClaimLink {
  const made = claimLink(raw)
  if (!made.link.startsWith('http') || made.link.length > MOST_LINK) throw new MalformedAnswer('claim link.link')
  return made
}

/** A confirm that signed answers the org's new version; one held for the root key (202) answers the handle of the held change. */
export function readConfirmation(raw: unknown): Confirmation {
  const given = typeof raw === 'object' && raw !== null ? (raw as Record<string, unknown>) : {}
  if (typeof given.version === 'number') return 'signed'
  if (typeof given.pending === 'string') return 'held'
  throw new MalformedAnswer('claim confirmation')
}
