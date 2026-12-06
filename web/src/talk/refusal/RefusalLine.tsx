import { Link } from '@tanstack/react-router'
import { useState } from 'react'
import { useI18n } from '../../i18n'
import { Icon } from '../../icons/Icon'
import { CustodySheet } from './CustodySheet'
import type { Refusal } from './refusalOf'
import '../../i18n/areas/talkRefusal'

/** The sentence for a refusal, in the glossary's words and never the node's own. */
export function useRefusalSentence(refusal: Refusal): string {
  const words = useI18n().t.talkRefusal
  if (refusal.kind !== 'runtime') return words.lines[refusal.kind]
  return 'reason' in refusal ? words.runtimeBecause(words.runtimeReasons[refusal.reason]) : words.lines.runtime
}

interface Props {
  refusal: Refusal
  /** Whether the node holds the message as expired, or as refused: the page's styles pick the two out. */
  state: 'expired' | 'refused'
  /** The words go back into the box as a new message. */
  onWriteAgain: () => void
}

/** The one next step a refusal has, if it has one: how to fix a key this team does not take, to write an expired message again, or to see the agents there are to talk to. */
function NextStep({ refusal, onWriteAgain, onOpenSheet }: { refusal: Refusal; onWriteAgain: () => void; onOpenSheet: () => void }) {
  const words = useI18n().t.talkRefusal
  if (refusal.kind === 'custody') return <button className="btn small" type="button" onClick={onOpenSheet}>{words.howToFix}</button>
  if (refusal.kind === 'expired') return <button className="btn small" type="button" onClick={onWriteAgain}>{words.writeAgain}</button>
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
 * The line under a message that did not arrive: a thin amber rule, the bold lead and one plain sentence for the cause, and the one next step beside it. A refusal the node
 * made stays in the thread as it is: there is nothing to discard.
 */
export function RefusalLine({ refusal, state, onWriteAgain }: Props) {
  const { t } = useI18n()
  const sentence = useRefusalSentence(refusal)
  const [isSheetOpen, setIsSheetOpen] = useState(false)
  return (
    <div className="talk-refusal">
      <p className={`talk-status is-${state}`}>
        <strong>{t.talkRefusal.lead}</strong>{sentence}
      </p>
      <NextStep refusal={refusal} onWriteAgain={onWriteAgain} onOpenSheet={() => setIsSheetOpen(true)} />
      {isSheetOpen ? <CustodySheet onClose={() => setIsSheetOpen(false)} /> : null}
    </div>
  )
}
