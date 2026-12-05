import { useI18n } from '../i18n'
import { useSignOut } from '../signout/useSignOut'
import type { ClaimProblem as Problem } from './useClaim'

/**
 * What stopped the claim, in one sentence with the amber rule, and the one button that fits: to sign out for a link made for another address (when the node has a way out to
 * name), else to try again; to reload for a sign-in that ended; to try again for a node that cannot be reached. The others are spent and have none.
 */
export function ClaimProblem({ problem, message, signOutPlace, onTryAgain }: { problem: Problem; message: string; signOutPlace: string | undefined; onTryAgain: () => void }) {
  const { t } = useI18n()
  const text = t.claim
  const signOut = useSignOut(problem === 'other-email', signOutPlace)
  const hasSignOut = signOut.status === 'at'
  const sentence = problem === 'failed' ? text.problems.failed(message) : problem === 'other-email' && !hasSignOut ? text.otherEmailWithoutSignOut : text.problems[problem]
  return (
    <>
      <p className="claim-problem" role="alert">{sentence}</p>
      {signOut.status === 'at' ? <a className="claim-button" href={signOut.href}>{text.signOut}</a> : null}
      {problem === 'signed-out' ? <button className="claim-button" type="button" onClick={() => window.location.reload()}>{text.reload}</button> : null}
      {(problem === 'other-email' && !hasSignOut) || problem === 'unreachable' ? <button className="claim-button" type="button" onClick={onTryAgain}>{text.tryAgain}</button> : null}
    </>
  )
}
