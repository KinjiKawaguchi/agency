import type { ClaimInput, ClaimState } from '../../claim/provisional'
import { at } from '../routes'
import { checked, type Transport } from './transport'

export interface ClaimCalls {
  /** Takes a seat with the code of a claim link and the key this browser made; the person's sign-in is the other half of the proof. */
  redeemClaim: (input: ClaimInput) => Promise<ClaimState>
  /** Where this sign-in's claim stands, for a page that is read again or waits for the owner: 404 when there is none. */
  claimState: () => Promise<ClaimState>
}

// The reader is fetched with the claim page, not with the script every page loads.
export const claimCalls = ({ get, post }: Transport): ClaimCalls => ({
  redeemClaim: async (input) => checked((await import('../claimAnswers')).readClaimState)(await post<unknown>(at('POST /api/claim'), input)),
  claimState: async () => checked((await import('../claimAnswers')).readClaimState)(await get<unknown>(at('GET /api/claim'))),
})
