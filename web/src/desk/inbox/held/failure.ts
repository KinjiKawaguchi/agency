import { ApiError, RETRIED_STATUSES } from '../../../api/errors'
import { quotableReason } from '../../../api/writeFailure'
import type { Messages } from '../../../i18n/en'
import { CannotApproveError } from '../../../rootchange/approval/useHeldApproval'

/**
 * What a failed approval says: the root's node's refusal in its own words, quoted (a change no longer held, an approval it does not take, approvals turned off), a limit
 * reached, a browser that cannot sign; anything else is that the node could not be asked, and nothing was approved.
 */
export function approvalFailureWords(error: unknown, text: Messages['heldApproval']): string {
  if (error instanceof CannotApproveError) return text.cannotSign
  if (!(error instanceof ApiError)) return text.failed
  if (error.status === 429) return text.busy
  if (error.status < 400 || error.status >= 500 || RETRIED_STATUSES.includes(error.status)) return text.failed
  const reason = quotableReason(error.message)
  return reason === '' ? text.notTaken : text.refused(reason)
}
