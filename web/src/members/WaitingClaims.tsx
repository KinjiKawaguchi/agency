import type { WaitingClaim } from '../api/calls/seatClaims'
import type { RootChangeRef } from '../api/clientApi'
import { useI18n } from '../i18n'
import { answerKey, isConfirmationOf } from './claimRules'
import type { ClaimAnswers } from './useClaimAnswers'
import '../i18n/areas/members'

interface Props {
  claims: readonly WaitingClaim[]
  held: readonly RootChangeRef[]
  answers: ClaimAnswers
}

/**
 * The people who wait for the owner: the seat, the browser's name, and the pairing code to compare with that person's screen. A confirmation that waits for the root key is said in place of
 * the button that sends it. While the node asks on its own screen, that is said and no approval is offered; where an approval would raise that prompt, the button is offered again.
 */
export function WaitingClaims({ claims, held, answers }: Props) {
  const { t } = useI18n()
  const text = t.members
  return (
    <ul className="mb-list">
      {claims.map((claim) => {
        const outcome = answers.outcomes.get(answerKey(claim))
        const isAsking = claim.screenPrompt === 'up'
        const isAskable = claim.screenPrompt === 'ready'
        const isWaitingForRoot = isAsking || isAskable || outcome === 'held' || held.some((change) => isConfirmationOf(change, claim))
        const isSending = answers.sending.has(claim.id)
        return (
          // A newer link's claim on the same seat is another card: the code the owner is comparing never changes in place under the button.
          <li key={answerKey(claim)} className="mb-member" aria-label={claim.seatLabel}>
            <p className="mb-name">
              <b>{claim.seatLabel}</b>
            </p>
            <p className="muted mb-facts">{claim.deviceLabel}</p>
            <p className="muted mb-facts">{text.claims.code}</p>
            <p className="mb-code">{claim.pairingCode}</p>
            {isWaitingForRoot ? <p className="mb-facts">{isAsking ? text.claims.onMac : text.held}</p> : null}
            <p className="mb-actions">
              {isWaitingForRoot && !isAskable ? null : (
                <button type="button" className="btn primary" disabled={isSending} onClick={() => answers.confirm(claim)}>
                  {text.claims.confirm}
                </button>
              )}
              <button type="button" className="btn" disabled={isSending} onClick={() => answers.reject(claim)}>
                {text.claims.reject}
              </button>
            </p>
            {outcome === 'failed' ? <p className="mb-failure" role="alert">{text.claims.failed}</p> : null}
          </li>
        )
      })}
    </ul>
  )
}
