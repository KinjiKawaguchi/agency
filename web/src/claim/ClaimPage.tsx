import { useI18n } from '../i18n'
import { Skeleton } from '../shared/Skeleton'
import { ClaimProblem } from './ClaimProblem'
import { ClaimDone, ClaimWaiting } from './ClaimSteps'
import { useClaim, type ClaimView } from './useClaim'
import './claim.css'

/** The heading of a step that has none of its own: the page's name, over a line that says where it stands. */
function Standing({ view }: { view: Exclude<ClaimView, { step: 'waiting' | 'in' }> }) {
  const { t } = useI18n()
  const text = t.claim
  return (
    <>
      <h1 className="claim-title">{text.title}</h1>
      {view.step === 'loading' ? (
        <>
          <p className="claim-sentence" role="status">{text.working}</p>
          <Skeleton kind="line" />
        </>
      ) : null}
      {view.step === 'no-code' ? <p className="claim-problem">{text.noCode}</p> : null}
      {view.step === 'unsupported' ? <p className="claim-problem" role="alert">{text.unsupported}</p> : null}
    </>
  )
}

/**
 * The page a claim link leads to once the person has signed in: it takes the seat with the key of this browser, shows the pairing code for the owner to compare, and says when the
 * person is in. It is one flat page with no frame and no bar of the app: a person who has not taken the seat has nothing of the app to open yet.
 */
export function ClaimPage() {
  const { t } = useI18n()
  const { view, retry } = useClaim()
  return (
    <main className="claim">
      <p className="claim-brand">{t.claim.brand}</p>
      {view.step === 'waiting' ? <ClaimWaiting claim={view.claim} /> : null}
      {view.step === 'in' ? <ClaimDone claim={view.claim} /> : null}
      {view.step === 'failed' ? (
        <>
          <h1 className="claim-title">{t.claim.title}</h1>
          <ClaimProblem problem={view.problem} message={view.message} signOutPlace={view.signOut} onTryAgain={retry} />
        </>
      ) : null}
      {view.step !== 'waiting' && view.step !== 'in' && view.step !== 'failed' ? <Standing view={view} /> : null}
    </main>
  )
}
