import type { Messages } from '../i18n/en'
import { printable } from '../shared/printable'
import { knownRefusalCode } from '../shared/refusalCode'
import { ApiError, RETRIED_STATUSES } from './errors'
import { SignInExpiredError } from './session'

/** What a write that failed was, by the status of the node's answer. `unreachable` is no answer at all. */
export type WriteFailureKind = 'unreachable' | 'refused' | 'forbidden' | 'gone' | 'tooLarge' | 'busy' | 'notAccepted' | 'couldNotAnswer'

/**
 * 400 and 409 are the node refusing this write for a reason that is the content (a limit passed, a change already held); 429 is a rate limit; 408, 425 and 5xx are the node not
 * taking it in time or at all, and a screen sees them only after the outbox has tried again; any other 4xx is a refusal with no reason to show.
 */
export function writeFailureKind(status: number | undefined): WriteFailureKind {
  if (status === undefined) return 'unreachable'
  if (status === 400 || status === 409) return 'refused'
  if (status === 403) return 'forbidden'
  if (status === 404) return 'gone'
  if (status === 413) return 'tooLarge'
  if (status === 429) return 'busy'
  // Stryker disable next-line EqualityOperator: 400 is a refusal above, so the status here is 401 or more whichever way the bound is written
  if (status >= 400 && status < 500 && !RETRIED_STATUSES.includes(status)) return 'notAccepted'
  return 'couldNotAnswer'
}

/** The longest reason of the node a line shows, counting the ellipsis, by code point as the node counts. */
const MAX_REASON = 200

// Every quotation mark (Unicode Quotation_Mark: the plain, the curly, the corner brackets, the half-width and the vertical forms, the guillemets), except the two apostrophes
// (U+0027 and U+2019, which are in words), and the double prime U+2033 and U+02EE, which are not marks but are drawn as a closer in some fonts: a reason that held one would
// end the quotation early, and the rest would read as ours. The opening ones go too, so that a reason cannot open a quotation of its own.
const QUOTATION_MARKS = /(?![\u0027\u2019])[\p{Quotation_Mark}\u2033\u02EE]/gu

/**
 * The node's reason as it is quoted: the quotation marks taken out, the spaces around it too (so that a reason of spaces is none), hidden characters made visible, cut with an ellipsis when it is longer than a line should carry. Nothing when
 * nothing is left.
 */
export function quotableReason(reason: string | undefined): string {
  const unquoted = (reason ?? '' /* stand-in-ok(optional): a refusal may come with no reason, and then it says only that it was not accepted */).replace(QUOTATION_MARKS, '').trim()
  const characters = [...printable(unquoted)]
  if (characters.length <= MAX_REASON) return characters.join('')
  return `${characters.slice(0, MAX_REASON - 1).join('').trimEnd()}…`
}

/**
 * What a failed write says of what happened, in our words, from the status of the node's answer (nothing when it gave none), the reason it gave, and its code. Of a 400 and a 409
 * the reason is the content: a code this client has words for is said in them and the node's sentence is left out; any other refusal (`invalid`, `conflict`, a code a newer node
 * gave, none from an older node) quotes the sentence, and one that came with none says that it was not accepted.
 */
export function writeTail(t: Messages, status: number | undefined, reason: string | undefined, code?: string): string {
  switch (writeFailureKind(status)) {
    case 'unreachable':
      return t.app.unreachable
    case 'refused': {
      const known = knownRefusalCode(code)
      if (known !== undefined) return t.app.writeRefusal[known]
      const shown = quotableReason(reason)
      return shown === '' ? t.app.writeNotAccepted : t.app.writeRefused(shown)
    }
    case 'forbidden':
      return t.app.writeForbidden
    case 'gone':
      return t.app.writeGone
    case 'tooLarge':
      return t.app.writeTooLarge
    case 'busy':
      return t.app.writeBusy
    case 'notAccepted':
      return t.app.writeNotAccepted
    case 'couldNotAnswer':
      return t.app.couldNotAnswer
  }
}

/** What a failed write says, with no head of the screen's own: for a place that has only this line to say. An expired sign-in is said by the banner's words. */
export function writeFailureTail(t: Messages, error: unknown): string {
  if (error instanceof SignInExpiredError) return t.app.signInExpired.message
  return writeTail(t, error instanceof ApiError ? error.status : undefined, error instanceof Error ? error.message : undefined, error instanceof ApiError ? error.code : undefined)
}

/** The whole line of a failed write: the screen's own sentence of what was being done, then what happened. An expired sign-in is said by the banner's words alone. */
export function writeFailureText(t: Messages, head: string, error: unknown): string {
  const tail = writeFailureTail(t, error)
  return error instanceof SignInExpiredError ? tail : t.app.writeFailure(head, tail)
}
