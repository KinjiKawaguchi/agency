import type { Me } from '../../../api/clientApi'
import { useDeviceCustody, useSigningState } from '../../../device/useDecide'
import { useI18n } from '../../../i18n'
import '../../../i18n/areas/deviceCustody'
import '../../../i18n/areas/heldApproval'
import type { HeldChange } from '../../../rootchange/changes'
import { approvalOfferOf } from '../../../rootchange/approval/offer'
import { useHeldApproval } from '../../../rootchange/approval/useHeldApproval'
import { approvalFailureWords } from './failure'
import { HeldApprovalSheet } from './HeldApprovalSheet'
import './held.css'

/**
 * Approving the held change from this browser, under the command that signs it on the root's node: offered only toward a node that gives `rootApprovals`, for a kind a browser
 * may approve, from a device of the change's org. Nothing is drawn while it is not known whether this browser is added, nor where approving is not for this node or this kind.
 */
export function HeldApprovalBox({ me, change, orgLabel }: { me: Me; change: HeldChange; orgLabel: string }) {
  const { t } = useI18n()
  const text = t.heldApproval
  const signing = useSigningState(change.org)
  const custody = useDeviceCustody(change.org)
  const offer = approvalOfferOf(me, change, signing === 'not-added' ? 'notAdded' : signing === 'ready' && custody !== undefined ? custody : 'checking')
  const { state, start, confirm, cancel } = useHeldApproval(change.org, change.id)
  if (state.step === 'signed') return <p className="held-approval-done" role="status">{text.signed(state.version, orgLabel)}</p>
  if (offer === 'off' || offer === 'notApprovable' || offer === 'checking') return null
  if (offer === 'notAdded') return <p className="hint">{text.notAdded}</p>
  if (offer === 'needsHardware' || state.step === 'needsHardware') return <p className="hint">{text.needsHardware}</p>
  const isReading = state.step === 'reading'
  return (
    <div className="held-approval">
      <p>{text.offer}</p>
      {state.step === 'failed' ? (
        <p className="held-approval-failed" role="alert">
          {approvalFailureWords(state.error, state.isSent, text)}
        </p>
      ) : null}
      <div>
        <button type="button" className="btn primary" onClick={start} disabled={isReading} aria-busy={isReading}>
          {isReading ? text.reading : state.step === 'failed' ? text.retry : text.approve}
        </button>
      </div>
      {state.step === 'confirm' || state.step === 'sending' ? <HeldApprovalSheet terms={state.terms} orgLabel={orgLabel} isSending={state.step === 'sending'} onConfirm={confirm} onCancel={cancel} /> : null}
    </div>
  )
}
