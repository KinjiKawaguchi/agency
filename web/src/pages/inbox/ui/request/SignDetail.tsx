import '@/i18n/areas/inboxPage'
import '@/i18n/areas/heldApproval'
import '@/i18n/areas/openRequest'
import '@/i18n/areas/rootChanges'
import { useState, type ReactNode } from 'react'
import type { Me } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { describeChange, titleOfChange } from '@/rootchange/describe'
import { useHeldNames } from '@/rootchange/useHeldNames'
import { PlainButton } from '@/shared/ui/plain-button'
import { WholeButton, type Whole } from '@/shared/whole'
import { placeLabelOf, type SignEntry } from '../../model/entries'
import { ChangeCard } from './ChangeCard'
import { HeadBar } from './HeadBar'
import { WithHeldApproval, type ApprovalParts } from './held/WithHeldApproval'
import './item.css'
import './request.css'
import './requestWhole.css'

interface SignDetailProps {
  me: Me
  entry: SignEntry
  /** Whether what is open has the whole window, kept by the page from one to the next. */
  whole: Whole
  onBack?: (() => void) | undefined
  /** Draws the button that approves at the foot of the change, in place of the buttons of its head; it is given none where this browser cannot approve it. */
  dock?: ((approve: ReactNode) => ReactNode) | undefined
  /** Told once this browser has approved the change. */
  onApproved?: (() => void) | undefined
}

/**
 * A change that waits for the root key's signature, opened: what it does, the card of what it holds, the command that signs it on the root key's node, and, where that node takes approvals from
 * the owner's devices, the approval of it from this browser, in the head.
 */
export function SignDetail(props: SignDetailProps) {
  const { me, entry, onApproved } = props
  if (!Array.isArray(me.rootApprovals)) return <Change {...props} act={null} button={null} said={<NotFromHere />} isCommandNeeded />
  return (
    <WithHeldApproval me={me} change={entry.change} orgLabel={entry.orgLabel} onApproved={onApproved}>
      {(parts) => <Change {...props} {...parts} />}
    </WithHeldApproval>
  )
}

/** The change; `act` is the button that approves it, `said` what came of approving it, or why it cannot be approved here. */
function Change({ entry, whole, onBack, dock, act, button, said, isCommandNeeded }: SignDetailProps & ApprovalParts) {
  const { t, fmt } = useI18n()
  const { change } = entry
  const names = useHeldNames([change])
  const titleId = `sign-title-${entry.key}`
  const meta = (
    <>
      <span className="request-team">{placeLabelOf(entry)}</span>
      <span className="request-when">{fmt.relative(change.receivedAt, t.time.justNow)}</span>
    </>
  )
  return (
    <article className="inbox-item is-request" aria-labelledby={titleId}>
      <div className="request-mid">
        <header className="request-head">
          <HeadBar titleId={titleId} title={titleOfChange(change, t.rootChanges, names)} meta={meta} onBack={onBack}>
            {dock === undefined ? <WholeButton isWhole={whole.whole === 'page'} words={{ enter: t.openRequest.whole, leave: t.openRequest.leaveWhole }} className="request-icon is-quiet" onToggle={() => whole.toggle('page')} /> : null}
            {dock === undefined ? act : null}
          </HeadBar>
        </header>
        <div className="request-scroll pane-scroll">
          <div className="request-body is-change">
            {said}
            <p>{describeChange(change, t.rootChanges, names)}</p>
            <ChangeCard change={change} names={names} orgLabel={placeLabelOf(entry)} />
            {isCommandNeeded ? <Command /> : null}
          </div>
        </div>
        {dock?.(button)}
      </div>
    </article>
  )
}

/** Why there is no button that approves: the node of the root key takes no approvals. */
function NotFromHere() {
  const { t } = useI18n()
  return <p className="hint">{t.heldApproval.notFromHere}</p>
}

/** The command that signs every change that waits, on the root key's node. */
function Command() {
  const { t } = useI18n()
  const text = t.inboxPage.detail
  const [isCopied, setIsCopied] = useState(false)
  const copy = (): void => {
    void navigator.clipboard?.writeText('agency root-sign').then(() => setIsCopied(true), () => undefined)
  }
  return (
    <div className="change-command">
      <p>{text.signHere}</p>
      <div className="inbox-cmd">
        <code>agency root-sign</code>
        <PlainButton look="outline" onClick={copy}>
          {text.copy}
        </PlainButton>
      </div>
      {isCopied ? <p role="status">{text.copied}</p> : null}
    </div>
  )
}
