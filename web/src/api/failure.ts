import type { Messages } from '../i18n/en'
import { ApiError, RETRIED_STATUSES } from './errors'
import { SignInExpiredError } from './session'

/**
 * What happened to a call that failed, by what the viewer can do about it, never by what the node wrote:
 * `signIn` is the sign-in that expired (the banner above the page says so), `cancelled` a call the page cancelled itself (not a failure at all),
 * `unreachable` no answer, `refused` an answer that says no (asking again says the same), `other` an answer that failed or cannot be read (asking again may help).
 */
export type FailureKind = 'signIn' | 'cancelled' | 'unreachable' | 'refused' | 'other'

export function failureKind(error: Error): FailureKind {
  if (error instanceof SignInExpiredError) return 'signIn'
  if (error instanceof DOMException && error.name === 'AbortError') return 'cancelled'
  if (!(error instanceof ApiError)) return 'unreachable'
  const isClientError = error.status >= 400 && error.status < 500
  return isClientError && !RETRIED_STATUSES.includes(error.status) ? 'refused' : 'other'
}

/** The sentence for a failed read, without asking to try again: for a screen that says when it tries again itself. A sentence of the node is never in it. */
export function failureSentence(t: Messages, error: Error): string {
  const kind = failureKind(error)
  if (kind === 'signIn') return t.app.signInExpired.nothingToShow
  if (kind === 'cancelled') return ''
  return t.app.failure[kind]
}

/** What to tell the viewer where a call to the node failed: the sentence, and to try again where trying again can change the answer. */
export function failureText(t: Messages, error: Error): string {
  const sentence = failureSentence(t, error)
  const kind = failureKind(error)
  return kind === 'unreachable' || kind === 'other' ? t.app.failure.advised(sentence) : sentence
}
