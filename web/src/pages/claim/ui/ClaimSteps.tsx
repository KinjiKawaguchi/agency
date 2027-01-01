import { Link } from '@tanstack/react-router'
import { Fragment } from 'react'
import { Icon } from '@/icons/Icon'
import { useI18n } from '@/i18n'
import type { ClaimState } from '@/api/claimShapes'
import { plainLook } from '@/shared/ui/plain-button'
import { Sentence } from './Sentence'
import '@/i18n/areas/claim'

/** The pairing code in its groups of four, which is how the owner reads it out and compares it. */
const groupsOf = (pairingCode: string): readonly string[] => pairingCode.split('-')

/** The step that waits for the owner: what to say, the code to say it with, and what happens next. No button, since the page moves on by itself. */
export function ClaimWaiting({ claim }: { claim: ClaimState }) {
  const { t } = useI18n()
  const text = t.claim
  return (
    <>
      <h1 className="claim-title">{text.waitingTitle}</h1>
      <p className="claim-seat"><Sentence parts={text.waitingSeat(claim.seat, claim.org)} /></p>
      <p className="claim-code" role="group" aria-label={text.codeLabel}>
        {groupsOf(claim.pairingCode).map((group, index) => (
          <Fragment key={index}>
            {index === 0 ? null : ' '}
            <span>{group}</span>
          </Fragment>
        ))}
      </p>
      <p className="claim-goes-on"><Icon name="clock" /><span>{text.waitingGoesOn}</span></p>
      <p className="claim-note">{text.compare}</p>
    </>
  )
}

/** The step once the owner has confirmed: a check, one sentence, and the way to the inbox. */
export function ClaimDone({ claim }: { claim: ClaimState }) {
  const { t } = useI18n()
  const text = t.claim
  return (
    <>
      <span className="claim-mark"><Icon name="check" /></span>
      <h1 className="claim-title">{text.inTitle}</h1>
      <p className="claim-sentence" role="status"><Sentence parts={text.inLead(claim.seat, claim.org)} /></p>
      <Link className={plainLook('primaryLarge')} to="/desk"><Icon name="inbox" />{text.toDesk}</Link>
    </>
  )
}
