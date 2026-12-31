// The mock node is loaded with the build's configuration, where `@/` is not known, and it runs `heldApproval.ts` and `leastCustody.ts`: these name what they run by a relative place.
export { APPROVAL_LIFE_MS, newOnce } from './model/heldApproval'
export { approvalOfferOf } from './model/offer'
export { CannotApproveError, useHeldApproval, type ApprovalStep } from './model/useHeldApproval'
