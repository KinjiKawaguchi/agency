import { ApiError } from '../api/errors'
import { SignInExpiredError } from '../api/session'
import { writeFailureTail, writeFailureText } from '../api/writeFailure'
import type { Messages } from '../i18n/en'

/** A failure the node gave (an answer with a status, an ended sign-in) or not reaching it at all (`fetch` rejects with a TypeError). */
const isFromTheNode = (failure: unknown): boolean => failure instanceof ApiError || failure instanceof SignInExpiredError || failure instanceof TypeError

/**
 * The line of a change of devices that failed: the screen's own sentence of what was being done, then what happened. What the node answered is said in the app's words by
 * its status (`writeFailureText`), with its reason only where it refused the change for one. A step the page stopped before it asked the node (the last device of an org,
 * no org to add it to, the account not read yet) is already a sentence of the page in the person's language, and the browser's reason when it could not sign is the
 * browser's: both are said as they are.
 */
export function deviceWriteFailure(t: Messages, head: string, failure: unknown): string {
  if (isFromTheNode(failure)) return writeFailureText(t, head, failure)
  return t.app.writeFailure(head, failure instanceof Error ? failure.message : String(failure))
}

/**
 * What happened, with no sentence of the screen's own before it, for a line that has its own words around a reason (a rename's "could not rename it in acme: <reason>"): said as
 * `deviceWriteFailure` says it, the app's words by what the node answered and its reason quoted only for a refusal of the change, and the page's own sentence as it is.
 */
export function deviceWriteReason(t: Messages, failure: unknown): string {
  if (isFromTheNode(failure)) return writeFailureTail(t, failure)
  return failure instanceof Error ? failure.message : String(failure)
}
