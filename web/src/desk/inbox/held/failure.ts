import { ApiError, RETRIED_STATUSES } from '../../../api/errors'
import { quotableReason } from '../../../api/writeFailure'
import type { Messages } from '../../../i18n/en'
import { CannotApproveError } from '../../../rootchange/approval/useHeldApproval'

/**
 * What a failed approval says: the root's node's refusal in its own words, quoted (a change no longer held, an approval it does not take, approvals turned off), a limit
 * reached, a browser that cannot sign. Anything else is no answer of the node: before the approval was sent, that nothing was approved, and after it, that whether it
 * arrived is not known.
 */
export function approvalFailureWords(error: unknown, isSent: boolean, text: Messages['heldApproval']): string {
  if (error instanceof CannotApproveError) return text.cannotSign
  const unanswered = isSent ? text.notKnown : text.failed
  if (!(error instanceof ApiError)) return unanswered
  if (error.status === 429) return text.busy
  if (error.status < 400 || error.status >= 500 || RETRIED_STATUSES.includes(error.status)) return unanswered
  const reason = quotableReason(error.message)
  return reason === '' ? text.notTaken : text.refused(reason)
}
