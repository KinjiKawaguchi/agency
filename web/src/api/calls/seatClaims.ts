import type { ClaimConfirmInput } from '../../../../bindings/ClaimConfirmInput'
import type { ClaimLink } from '../../../../bindings/ClaimLink'
import type { ClaimLinkInput } from '../../../../bindings/ClaimLinkInput'
import type { ClaimLinkStatus } from '../../../../bindings/ClaimLinkStatus'
import type { ClaimList } from '../../../../bindings/ClaimList'
import { at } from '../routes'
import { checked, type Transport } from './transport'

export type { ClaimLink } from '../../../../bindings/ClaimLink'
export type { ClaimLinkStatus } from '../../../../bindings/ClaimLinkStatus'
export type { ClaimList } from '../../../../bindings/ClaimList'
export type { WaitingClaim } from '../../../../bindings/WaitingClaim'

/** What a confirmation came to: the seat is now a member, or the confirmation waits for the root key's signature. */
export type Confirmation = 'signed' | 'held'

export interface SeatClaimsCalls {
  /** One invitation, without an address or a link. */
  claimLinkStatus: (org: string, seat: string) => Promise<ClaimLinkStatus>
  /** The people who opened a claim link and wait for the owner; the owner's alone (403 for anyone else). */
  waitingClaims: () => Promise<ClaimList>
  /** Makes the claim link of one open seat for the person with this address. The link is answered this once. */
  makeClaimLink: (org: string, seat: string, email: string) => Promise<ClaimLink>
  /** `pairingCode` is the one the owner was shown and compared with the person's screen. */
  confirmClaim: (claim: string, pairingCode: string) => Promise<Confirmation>
  rejectClaim: (claim: string) => Promise<void>
}

// The readers of a screen that loads on demand are fetched with it, not with the script every page loads.
export const seatClaimsCalls = ({ get, post }: Transport): SeatClaimsCalls => ({
  claimLinkStatus: async (org, seat) => {
    const raw = await get<unknown>(at('GET /api/orgs/{org}/seats/{seat}/claim-link-status', { org, seat }))
    return checked((await import('../seatClaimsAnswers')).readClaimLinkStatus)(raw)
  },
  waitingClaims: async () => {
    const raw = await get<unknown>(at('GET /api/claims'))
    return checked((await import('../seatClaimsAnswers')).readClaimList)(raw)
  },
  makeClaimLink: async (org, seat, email) => {
    const raw = await post<unknown>(at('POST /api/orgs/{org}/seats/{seat}/claim-link', { org, seat }), { email } satisfies ClaimLinkInput)
    return checked((await import('../seatClaimsAnswers')).readClaimLink)(raw)
  },
  confirmClaim: async (claim, pairingCode) => {
    const raw = await post<unknown>(at('POST /api/claims/{id}/confirm', { id: claim }), { pairingCode } satisfies ClaimConfirmInput)
    return checked((await import('../seatClaimsAnswers')).readConfirmation)(raw)
  },
  rejectClaim: async (claim) => {
    await post<unknown>(at('POST /api/claims/{id}/reject', { id: claim }), {})
  },
})
