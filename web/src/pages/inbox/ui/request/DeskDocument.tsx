import type { Ref } from 'react'
import type { Me } from '@/api/clientApi'
import type { TeamView } from '@/api/teamview'
import type { DeskItem } from '@/entities/request'
import { OnDemandPart } from '@/shared/lib/loading'
import type { Whole } from '@/shared/whole'
import type { Conditions } from '../../model/conditions'
import type { SignEntry } from '../../model/entries'
import type { useDecision } from '../decide/useDecision'
import { InboxItemSkeleton } from '../InboxSkeleton'
import { decidedDetail, missingRequest, receipt } from './documentParts'
import { openRequest, signDetail } from './parts'
import type { SendPlaces } from './useSendPlaces'

interface DeskDocumentProps {
  me: Me
  current: DeskItem | undefined
  answer: { item: DeskItem; id: string; choice: string | undefined; note: string } | undefined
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
  hasUnreadTeams: boolean
  onNext: (() => void) | undefined
  onBack: () => void
  isPhone: boolean
}

/** The open document is drawn beside the list or on its own screen. The desk holds decision state and keyboard guards. */
export function DeskDocument({ me, selectedSign, decidedId, teams, answer, current, decision, conditions, onConditionsChange, whole, sendPlaces, isCovered, isLoading, hasUnreadTeams, onNext, onBack, isPhone }: DeskDocumentProps) {
  const phoneBack = isPhone ? onBack : undefined
  const skeleton = <InboxItemSkeleton />
  if (selectedSign !== undefined) return (
    <OnDemandPart key="sign" source={signDetail} shape={skeleton}>
      {(SignDetail) => <SignDetail key={selectedSign.key} me={me} entry={selectedSign} whole={whole} onBack={phoneBack} />}
    </OnDemandPart>
  )
  if (decidedId !== undefined) return (
    <OnDemandPart key="decided" source={decidedDetail} shape={skeleton}>
      {(DecidedDetail) => <DecidedDetail key={decidedId} me={me} id={decidedId} views={teams.map((team) => team.view)} whole={whole} onBack={phoneBack} />}
    </OnDemandPart>
  )
  if (answer !== undefined) return (
    <OnDemandPart key="receipt" source={receipt} shape={skeleton}>
      {(Receipt) => <Receipt {...answer} me={me} whole={whole} onNext={onNext} onBack={phoneBack} />}
    </OnDemandPart>
  )
  if (current === undefined) return isLoading ? skeleton : (
    <OnDemandPart source={missingRequest} shape={skeleton}>
      {(MissingRequest) => <MissingRequest isUnread={hasUnreadTeams} onBack={onBack} />}
    </OnDemandPart>
  )
  return (
    <OnDemandPart key="request" source={openRequest} shape={skeleton}>
      {(InboxItem) => (
        <InboxItem key={current.key} me={me} item={current} draft={decision.draft} confirm={decision.confirm} signing={decision.signing} conditions={conditions} onConditionsChange={onConditionsChange} onChange={decision.change} onSend={decision.requestSend} isHeld={decision.watching.isHeld} onReadExplanation={decision.watching.read} whole={whole} sendPlaces={sendPlaces} isCovered={isCovered} onNext={onNext} onBack={phoneBack} />
      )}
    </OnDemandPart>
  )
}
