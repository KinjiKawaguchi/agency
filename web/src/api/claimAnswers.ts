// Where a sign-in's claim stands (`GET /api/claim`, and the answer of `POST /api/claim`). The claim page is the first page of a person who has nothing of the app yet, so what it reads of
// the answer is checked here, before the page indexes into it: the state (`waiting` or `in`, any other word is taken as waiting by the page), the seat's and the org's label, and the pairing code.
import type { ClaimState } from '../claim/provisional'
import { obj, reading, text, word } from './shape'

const claimShape = obj<ClaimState>({ state: word(), seat: text, org: text, pairingCode: text })

export const readClaimState = reading<ClaimState>(claimShape, 'claim')
