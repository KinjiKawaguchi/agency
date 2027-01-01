import type { Ref } from 'react'
import type { Me } from '@/api/clientApi'
import type { TeamView } from '@/api/teamview'
import type { RecoverAnswer } from './ReceiptCard'
import type { DeskItem } from '@/entities/request'
import { printable } from '@/shared/printable'
import { OnDemandPart } from '@/shared/lib/loading'
import type { Whole } from '@/shared/whole'
import type { Conditions } from '../../model/conditions'
import type { SignEntry } from '../../model/entries'
import { sentTextOf } from '../../model/placedComment'
import type { useDecision } from '../decide/useDecision'
import type { Choice } from '../run/choice'
import { InboxItemSkeleton } from '../InboxSkeleton'
import { decidedDetail, missingRequest, receipt } from './documentParts'
import { openRequest, signDetail } from './parts'
import type { SendPlaces } from './useSendPlaces'
import type { useRequestRead } from './useRequestRead'
import { FirstPost } from './FirstPost'
import { HeadBar } from './HeadBar'

interface DeskDocumentProps {
  me: Me
  current: DeskItem | undefined
  answer: { item: DeskItem; id: string; choice: string | undefined; note: string } | undefined
  /** The answer to the open request that the device is signing now. */
  signed: Choice | undefined
  selectedSign: SignEntry | undefined
  decidedId: string | undefined
  teams: readonly { view: TeamView }[]
  decision: Pick<ReturnType<typeof useDecision>, 'draft' | 'change' | 'confirm' | 'requestSend' | 'signing' | 'watching'>
  conditions: Conditions
  onConditionsChange: (next: Conditions) => void
  whole: Whole
  sendPlaces: Ref<SendPlaces>
  isCovered: boolean
  isLoading: boolean
  requestRead: ReturnType<typeof useRequestRead>
  onNext: (() => void) | undefined
  onBack: () => void
  onRecover: RecoverAnswer
  isPhone: boolean
}

/** The open document is drawn beside the list or on its own screen. The desk holds decision state and keyboard guards. */
export function DeskDocument({ me, selectedSign, decidedId, teams, answer, signed, current, decision, conditions, onConditionsChange, whole, sendPlaces, isCovered, isLoading, requestRead, onNext, onBack, onRecover, isPhone }: DeskDocumentProps) {
  const phoneBack = isPhone ? onBack : undefined
  const skeleton = <InboxItemSkeleton />
  if (selectedSign !== undefined) return (
    <OnDemandPart key="sign" source={signDetail} shape={skeleton}>
      {(SignDetail) => <SignDetail key={selectedSign.key} me={me} entry={selectedSign} whole={whole} onBack={phoneBack} />}
    </OnDemandPart>
  )
  if (decidedId !== undefined) return (
    <OnDemandPart key="decided" source={decidedDetail} shape={skeleton}>
      {(DecidedDetail) => <DecidedDetail key={decidedId} me={me} id={decidedId} views={teams.map((team) => team.view)} whole={whole} onBack={phoneBack} onRecover={onRecover} />}
    </OnDemandPart>
  )
  const shown = signed === undefined ? answer : { item: signed.item, id: `signing:${signed.key}`, choice: signed.said, note: sentTextOf(signed.draft), isSigning: true }
  if (shown !== undefined) return (
    <OnDemandPart key="receipt" source={receipt} shape={skeleton}>
      {(Receipt) => <Receipt key={shown.id} {...shown} me={me} whole={whole} onNext={onNext} onBack={phoneBack} onRecover={onRecover} />}
    </OnDemandPart>
  )
  if (current === undefined) {
    const previous = requestRead.reported ?? requestRead.previous
    if (previous !== undefined) return <LastRead item={previous} onBack={phoneBack} />
    if (requestRead.waitingForSignIn) return null
    return isLoading ? skeleton : (
      <OnDemandPart source={missingRequest} shape={skeleton}>
        {(MissingRequest) => <MissingRequest isUnread={!requestRead.isGone} onBack={onBack} />}
      </OnDemandPart>
    )
  }
  return (
    <OnDemandPart key="request" source={openRequest} shape={skeleton}>
      {(InboxItem) => (
        <InboxItem key={current.key} me={me} item={current} draft={decision.draft} confirm={decision.confirm} signing={decision.signing} conditions={conditions} onConditionsChange={onConditionsChange} onChange={decision.change} onSend={decision.requestSend} isHeld={decision.watching.isHeld} onReadExplanation={decision.watching.read} whole={whole} sendPlaces={sendPlaces} isCovered={isCovered} onNext={onNext} onBack={phoneBack} />
      )}
    </OnDemandPart>
  )
}

/** Keep what was read in view while a new read or a kept answer prevents acting on the request. */
function LastRead({ item, onBack }: { item: DeskItem; onBack: (() => void) | undefined }) {
  const author = item.drafter?.label ?? printable(item.request.from)
  return (
    <article className="inbox-item is-request" aria-labelledby="request-last-title">
      <div className="request-mid">
        <header className="request-head">
          <HeadBar titleId="request-last-title" title={item.request.title} meta={author} onBack={onBack}>{null}</HeadBar>
        </header>
        <div className="request-scroll pane-scroll">
          <div className="request-body">
            <FirstPost request={item.request} author={author} />
          </div>
        </div>
      </div>
    </article>
  )
}
