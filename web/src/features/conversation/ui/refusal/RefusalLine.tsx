import { Link } from '@tanstack/react-router'
import { useState } from 'react'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { LoadFailed, onDemand, useOnDemand } from '@/shared/lib/loading'
import { PlainButton } from '@/shared/ui/plain-button'
import { NotGone } from '../Said'
import type { Refusal } from '../../model/refusalOf'
import '@/i18n/areas/talkRefusal'

/** The sheet is seldom opened, so its files come once its button is pointed at, focused or pressed. */
const custodySheet = onDemand(() => import('./CustodySheet').then((module) => module.CustodySheet))

/** The sentence for a refusal, in the glossary's words and never the node's own. */
export function useRefusalSentence(refusal: Refusal): string {
  const words = useI18n().t.talkRefusal
  if (refusal.kind !== 'runtime') return words.lines[refusal.kind]
  return 'reason' in refusal ? words.runtimeBecause(words.runtimeReasons[refusal.reason]) : words.lines.runtime
}

interface Props {
  refusal: Refusal
  /** Whether the node holds the message as expired, or as refused. */
  state: 'expired' | 'refused'
  /** The words go back into the box as a new message. */
  onWriteAgain: () => void
}

/** The one next step a refusal has, if it has one: how to fix a key this team does not take, to write an expired message again, or to see the agents there are to talk to. */
function NextStep({ refusal, onWriteAgain, onOpenSheet, onNearSheet }: { refusal: Refusal; onWriteAgain: () => void; onOpenSheet: () => void; onNearSheet: () => void }) {
  const words = useI18n().t.talkRefusal
  if (refusal.kind === 'custody') {
    return (
      <PlainButton look="outline" onClick={onOpenSheet} onPointerEnter={onNearSheet} onFocus={onNearSheet}>
        {words.howToFix}
      </PlainButton>
    )
  }
  if (refusal.kind === 'expired') return <PlainButton look="outline" onClick={onWriteAgain}>{words.writeAgain}</PlainButton>
  if (refusal.kind === 'noAgent') {
    return (
      <Link to="/talk" className="icon-button" title={words.seeAgents} aria-label={words.seeAgents}>
        <Icon name="agent" />
      </Link>
    )
  }
  return null
}

/**
 * The line under a message that did not arrive: that it did not, one plain sentence for the cause behind its ⓘ, and the one next step beside it. A refusal the node made
 * stays in the thread as it is: there is nothing to discard.
 */
export function RefusalLine({ refusal, state, onWriteAgain }: Props) {
  const { t } = useI18n()
  const sentence = useRefusalSentence(refusal)
  const [isSheetOpen, setIsSheetOpen] = useState(false)
  const { part: Sheet, failures, ask, warm } = useOnDemand(custodySheet)
  const openSheet = (): void => {
    setIsSheetOpen(true)
    ask()
  }
  return (
    <div className="talk-refusal">
      <NotGone state={state} what={t.talkRefusal.lead}>
        {sentence}
      </NotGone>
      <NextStep refusal={refusal} onWriteAgain={onWriteAgain} onOpenSheet={openSheet} onNearSheet={warm} />
      {isSheetOpen && Sheet !== undefined ? <Sheet onClose={() => setIsSheetOpen(false)} /> : null}
      {isSheetOpen && Sheet === undefined && failures > 0 ? <LoadFailed failures={failures} onTryAgain={ask} waiting={null} isPart /> : null}
    </div>
  )
}
