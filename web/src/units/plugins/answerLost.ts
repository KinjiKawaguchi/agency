import { ApiError } from '../../api/errors'
import { SignInExpiredError } from '../../api/session'
import { writeFailureKind } from '../../api/writeFailure'

/**
 * Whether a write failed with no answer to say what became of it: the node did not answer (no status at all), or answered that it could not (a 5xx), or gave an answer this client cannot
 * read. A refusal is an answer, and so is an expired sign-in, which says the write was not taken.
 */
export const isAnswerLost = (error: unknown): boolean => {
  if (error instanceof SignInExpiredError) return false
  return !(error instanceof ApiError) || writeFailureKind(error.status) === 'couldNotAnswer'
}
