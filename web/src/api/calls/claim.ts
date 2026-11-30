import type { ClaimInput, ClaimState } from '../../claim/provisional'
import { at } from '../routes'
import type { Transport } from './transport'

export interface ClaimCalls {
  /** Takes a seat with the code of a claim link and the key this browser made; the person's sign-in is the other half of the proof. */
  redeemClaim: (input: ClaimInput) => Promise<ClaimState>
  /** Where this sign-in's claim stands, for a page that is read again or waits for the owner: 404 when there is none. */
  claimState: () => Promise<ClaimState>
}

export const claimCalls = ({ get, post }: Transport): ClaimCalls => ({
  redeemClaim: (input) => post<ClaimState>(at('POST /api/claim'), input),
  claimState: () => get<ClaimState>(at('GET /api/claim')),
})
