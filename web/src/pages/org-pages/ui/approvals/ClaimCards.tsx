import type { WaitingClaim } from '@/api/calls/seatClaims'
import type { RootChangeRef } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Button } from '@/shared/ui/button'
import { Info } from '@/shared/ui/info'
import { answerKey, isConfirmationOf } from './claimRules'
import type { ClaimAnswers } from './useClaimAnswers'
import '@/i18n/areas/members'

interface Props {
  claims: readonly WaitingClaim[]
  held: readonly RootChangeRef[]
  answers: ClaimAnswers
}

/**
 * The people who wait for the owner: the seat, the browser's name, and the pairing code to compare with that person's screen. A confirmation that waits for the root key is said in place of
 * the button that sends it. While the node asks on its own screen, that is said and no approval is offered; where an approval would raise that prompt, the button is offered again.
 */
export function ClaimCards({ claims, held, answers }: Props) {
  return (
    <ul className="claims">
      {/* A newer link's claim on the same seat is another card: the code the owner is comparing never changes in place under the button. */}
      {claims.map((claim) => (
        <ClaimCard key={answerKey(claim)} claim={claim} held={held} answers={answers} />
      ))}
    </ul>
  )
}

function ClaimCard({ claim, held, answers }: { claim: WaitingClaim; held: readonly RootChangeRef[]; answers: ClaimAnswers }) {
  const text = useI18n().t.members
  const outcome = answers.outcomes.get(answerKey(claim))
  const isAsking = claim.screenPrompt === 'up'
  const isAskable = claim.screenPrompt === 'ready'
  const isWaitingForRoot = isAsking || isAskable || outcome === 'held' || held.some((change) => isConfirmationOf(change, claim))
  const isSending = answers.sending.has(claim.id)
  return (
    <li className="claim" aria-label={claim.seatLabel}>
      <p className="claim-name">
        <span className="claim-face">
          <Icon name="person" />
        </span>
        <b>{claim.seatLabel}</b>
        <Info label={text.claims.aboutJoining}>{text.claims.joining}</Info>
      </p>
      <div className="claim-code">
        <p>
          {text.claims.code}
          <Info label={text.claims.aboutCode}>{text.claims.compare}</Info>
        </p>
        <strong>{claim.pairingCode}</strong>
        <p>
          <Icon name="devices" />
          <span>{claim.deviceLabel}</span>
        </p>
      </div>
      {isWaitingForRoot ? (
        <p className="claim-waits">
          <Icon name="clock" />
          <span>{isAsking ? text.claims.onMac : text.held}</span>
        </p>
      ) : null}
      <div className="claim-actions">
        {isWaitingForRoot && !isAskable ? null : (
          <Button disabled={isSending} onClick={() => answers.confirm(claim)}>
            {text.claims.confirm}
          </Button>
        )}
        <Button variant="outline" disabled={isSending} onClick={() => answers.reject(claim)}>
          {text.claims.reject}
        </Button>
      </div>
      {outcome === 'failed' ? (
        <p className="claim-failure" role="alert">
          {text.claims.failed}
        </p>
      ) : null}
    </li>
  )
}
