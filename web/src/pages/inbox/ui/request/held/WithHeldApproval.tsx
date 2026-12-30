import '@/i18n/areas/deviceCustody'
import '@/i18n/areas/heldApproval'
import { useEffect, useRef, useState, type ReactNode } from 'react'
import type { Me } from '@/api/clientApi'
import { useDeviceCustody, useSigningState } from '@/device/useDecide'
import { useI18n } from '@/i18n'
import { approvalOfferOf } from '@/rootchange/approval/offer'
import { useHeldApproval, type ApprovalStep } from '@/rootchange/approval/useHeldApproval'
import type { HeldChange } from '@/rootchange/changes'
import { FramedNotice } from '@/shared/ui/framed-notice'
import { PlainButton } from '@/shared/ui/plain-button'
import { DecideMenu } from '../../decide/DecideMenu'
import { SentCard } from '../SentCard'
import { approvalFailureWords } from './failure'
import { HeldApprovalSheet } from './HeldApprovalSheet'
import './held.css'

interface WithHeldApprovalProps {
  me: Me
  change: HeldChange
  orgLabel: string
  /**
   * Draws the change with the button that approves it for its head, and what is said of approving it for over the change. `isCommandNeeded` is whether the command of the root key's node is
   * to be shown: not where this browser approves the change, unless that failed, nor while it is being found out whether it may.
   */
  children: (parts: ApprovalParts) => ReactNode
  /** Told once this browser has approved the change. */
  onApproved?: (() => void) | undefined
}

export interface ApprovalParts {
  /** The button of the head, with the menu that approves. */
  act: ReactNode
  /** The button that approves, by itself: what is approved is confirmed on the sheet either way. */
  button: ReactNode
  said: ReactNode
  isCommandNeeded: boolean
}

const isOnSheet = (state: ApprovalStep): boolean => state.step === 'confirm' || state.step === 'sending'
const nothingToLoad = (): void => undefined

/**
 * Approving the held change from this browser, from the head of the change: offered only toward a node that gives `rootApprovals`, for a kind a browser may approve, from a device of the
 * change's org. Nothing is drawn while it is not known whether this browser is added, nor where approving is not for this node or this kind.
 */
export function WithHeldApproval({ me, change, orgLabel, children, onApproved }: WithHeldApprovalProps) {
  const { t } = useI18n()
  const text = t.heldApproval
  const signing = useSigningState(change.org)
  const custody = useDeviceCustody(change.org)
  const offer = approvalOfferOf(me, change, signing === 'not-added' ? 'notAdded' : signing === 'ready' && custody !== undefined ? custody : 'checking')
  const { state, start, confirm, cancel } = useHeldApproval(change.org, change.id)
  const isOffered = offer === 'offered' && state.step !== 'signed' && state.step !== 'needsHardware'
  // Only while the device's own state is read: where that could not be read, the offer is not known either, and the command is the way that is left.
  const isFindingOut = offer === 'checking' && signing === 'checking'
  const isCommandNeeded = state.step !== 'signed' && !isFindingOut && (!isOffered || state.step === 'failed')
  useApproved(state.step === 'signed', onApproved)
  const { button: head, isMenuShown, setMenuOpen, leaveMenu } = useApprovalMenu(isOnSheet(state))
  const isReading = state.step === 'reading'
  const reason = state.step === 'failed' ? approvalFailureWords(state.error, state.isSent, text) : undefined
  const readsAgainInFrame = reason === text.notKnown
  const approvalButton = !isOffered || readsAgainInFrame ? null : (
    <PlainButton look="primary" onClick={start} disabled={isReading} aria-busy={isReading}>
      {isReading ? text.reading : reason === undefined ? text.approve : text.retry}
    </PlainButton>
  )
  const failure = reason === undefined ? null : failedApproval(reason, isOffered && readsAgainInFrame ? start : undefined, text)
  const act = !isOffered ? null : (
    <span className="held-approval-act" ref={head}>
      <DecideMenu id={`approve-${change.id}`} label={text.confirm} isOpen={isMenuShown} hasDraft={false} onOpenChange={setMenuOpen} isEscapeTaken={false} onApproach={nothingToLoad}>
        <div className="held-approval">
          <p>{text.offer}</p>
          {reason === undefined ? approvalButton : failedApproval(reason, start, text)}
        </div>
      </DecideMenu>
    </span>
  )
  return (
    <>
      {children({ act, button: approvalButton, said: isMenuShown && failure !== null ? null : (saidOf() ?? failure), isCommandNeeded })}
      {isOffered && (state.step === 'confirm' || state.step === 'sending') ? <HeldApprovalSheet terms={state.terms} orgLabel={orgLabel} isSending={state.step === 'sending'} onConfirm={leaveMenu(confirm)} onCancel={leaveMenu(cancel)} /> : null}
    </>
  )

  /** That it is signed, or why this browser cannot approve it. */
  function saidOf(): ReactNode {
    if (state.step === 'signed') return <SentCard title={text.signed(state.version, orgLabel)} />
    if (offer === 'notAdded') return <FramedNotice title={text.cannotApproveHere} reason={text.notAdded} />
    if (offer === 'needsHardware' || state.step === 'needsHardware') return <FramedNotice title={text.cannotApproveHere} reason={text.needsHardware} />
    // Where the devices could not be read nothing is known of this browser, so nothing is said of it.
    const isKnownNotToBe = offer === 'off' || offer === 'notApprovable' || signing === 'unsupported'
    return isKnownNotToBe ? <p className="hint">{text.notFromHere}</p> : undefined
  }
}

function failedApproval(reason: string, onRead: (() => void) | undefined, text: ReturnType<typeof useI18n>['t']['heldApproval']) {
  const isUnconfirmed = reason === text.notKnown
  const title = isUnconfirmed ? text.unconfirmed : text.cannotApproveHere
  const actions = onRead === undefined ? undefined : <PlainButton look="outline" onClick={onRead}>{isUnconfirmed ? text.readAgain : text.retry}</PlainButton>
  return <FramedNotice className="held-approval-failed" title={title} reason={reason} actions={actions} />
}

function useApprovalMenu(isSheetOpen: boolean) {
  const [isMenuOpen, setMenuOpen] = useState(false)
  const button = useRef<HTMLSpanElement>(null)
  // The menu goes as the sheet comes, with the button that opened it: the focus goes back to the head's button when the sheet is left.
  const wasOnSheet = useRef(false)
  useEffect(() => {
    if (wasOnSheet.current && !isSheetOpen) button.current?.querySelector('button')?.focus()
    wasOnSheet.current = isSheetOpen
  }, [isSheetOpen])
  const leaveMenu = (act: () => void) => (): void => {
    setMenuOpen(false)
    act()
  }
  return { button, isMenuShown: isMenuOpen && !isSheetOpen, setMenuOpen, leaveMenu }
}

function useApproved(isApproved: boolean, onApproved: (() => void) | undefined) {
  const tell = useRef(onApproved)
  useEffect(() => {
    tell.current = onApproved
  })
  useEffect(() => {
    if (isApproved) tell.current?.()
  }, [isApproved])
}
