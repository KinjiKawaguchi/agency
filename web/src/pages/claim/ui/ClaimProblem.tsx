import { writeFailureText } from '@/api/writeFailure'
import { useI18n } from '@/i18n'
import type { Messages } from '@/i18n/en'
import { useSignOut } from '@/features/sign-out'
import { PlainButton, plainLook } from '@/shared/ui/plain-button'
import { canTryAgain, type ClaimFailed } from '../model/useClaim'
import '@/i18n/areas/claim'

/**
 * What stopped the claim, in one sentence: a refusal none of the known ones is said in the app's words by the node's status (`writeFailureText`), after the page's own
 * sentence that the seat could not be taken; the node's reason shows only where the node refused it for one (400). A key this browser could not make says so with the
 * browser's reason.
 */
function sentenceOf(t: Messages, failure: ClaimFailed, hasSignOut: boolean): string {
  const text = t.claim
  switch (failure.problem) {
    case 'failed':
      return writeFailureText(t, text.problems.failed, failure.error)
    case 'key-failed':
      return text.keyFailed(failure.reason)
    case 'other-email':
      return hasSignOut ? text.problems['other-email'] : text.otherEmailWithoutSignOut
    default:
      return text.problems[failure.problem]
  }
}

/**
 * What stopped the claim, in one sentence with the amber rule, and the one button that fits: to sign out for a link made for another address (when the node has a way out to
 * name), else to try again; to reload for a sign-in that ended; to try again where the node can take the code later (out of reach, busy, not answering in time). The others
 * are spent and have none.
 */
export function ClaimProblem({ failure, onTryAgain }: { failure: ClaimFailed; onTryAgain: () => void }) {
  const { t } = useI18n()
  const text = t.claim
  const signOut = useSignOut(failure.problem === 'other-email', 'signOut' in failure ? failure.signOut : undefined)
  const hasSignOut = signOut.status === 'at'
  const isReload = failure.problem === 'signed-out'
  return (
    <>
      <p className="claim-problem" role="alert">{sentenceOf(t, failure, hasSignOut)}</p>
      {hasSignOut ? <a className={plainLook('primaryLarge')} href={signOut.href}>{text.signOut}</a> : null}
      {isReload ? <PlainButton look="primaryLarge" onClick={() => window.location.reload()}>{text.reload}</PlainButton> : null}
      {!hasSignOut && !isReload && canTryAgain(failure) ? <PlainButton look="primaryLarge" onClick={onTryAgain}>{text.tryAgain}</PlainButton> : null}
    </>
  )
}
