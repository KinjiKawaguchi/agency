import { useState } from 'react'
import { useI18n } from '@/i18n'
import { Button } from '@/shared/ui/button'
import { thingOf, type ChangeLine } from './historyLines'
import { KindIcon } from '../kind/KindIcon'
import { useOwnWords } from './kinds'
import '@/i18n/areas/history'

/** How many changes of one entry are shown before the rest is asked for. */
const MOST = 4

/** The changes of an entry. Of one that was looked for, those that fit stand alone and the rest is a press away. */
export function Changes({ changes, fitting, isWhole }: { changes: readonly ChangeLine[]; fitting: readonly ChangeLine[]; isWhole: boolean }) {
  const text = useI18n().t.history
  const [isOpened, setOpened] = useState(false)
  if (changes.length === 0) return <p className="muted hs-none">{text.noChanges}</p>
  const shown = isWhole || isOpened ? changes : fitting.length < changes.length ? fitting : firstOf(changes)
  return (
    <ul className="hs-changes" data-opened={isOpened || undefined}>
      {shown.map((change, index) => (
        <OneChange key={`${index}:${change.said}`} change={change} />
      ))}
      {shown.length === changes.length ? null : (
        <li>
          <Button variant="ghost" size="sm" onClick={() => setOpened(true)}>
            {text.moreChanges(changes.length - shown.length)}
          </Button>
        </li>
      )}
    </ul>
  )
}

// One change left out would take the same room as the button.
const firstOf = (changes: readonly ChangeLine[]): readonly ChangeLine[] => (changes.length <= MOST + 1 ? changes : changes.slice(0, MOST))

/** One change: what was done, to what, and the node's sentence, which says more than the fields do (what a budget became, who answers only). Without the fields, the sentence alone. */
function OneChange({ change: { said, fields } }: { change: ChangeLine }) {
  const { kinds } = useI18n().t.history
  const { subjectOf } = useOwnWords()
  if (fields === undefined) return <li>{said}</li>
  const thing = thingOf(fields)
  const subject = subjectOf(fields.about)
  return (
    <li className="hs-change">
      <KindIcon kind={fields.kind} label={kinds[fields.kind]} />
      <span>
        {thing === undefined ? null : <b>{thing}</b>} {subject === undefined ? null : thing === undefined ? <b>{subject}</b> : <span>{subject}</span>} <small>{said}</small>
      </span>
    </li>
  )
}
