import { useState } from 'react'
import { useI18n } from '@/i18n'
import { Button } from '@/shared/ui/button'
import { KindIcon } from '../kind/KindIcon'
import type { ChangeLine, OwnWords } from './historyLines'
import { moreOf } from './sayings'
import '@/i18n/areas/history'

/** How many changes of one entry are shown before the rest is asked for. */
const MOST = 4

/** The changes of an entry. Of one that was looked for, those that fit stand alone and the rest is a press away. */
export function Changes({ changes, fitting, isWhole, own }: { changes: readonly ChangeLine[]; fitting: readonly ChangeLine[]; isWhole: boolean; own: OwnWords }) {
  const text = useI18n().t.history
  const [isOpened, setOpened] = useState(false)
  if (changes.length === 0) return <p className="hs-none">{text.noChanges}</p>
  const shown = isWhole || isOpened ? changes : fitting.length < changes.length ? fitting : firstOf(changes)
  return (
    <ul className="hs-changes" data-opened={isOpened || undefined}>
      {shown.map((change, index) => (
        <OneChange key={`${index}:${change.said}`} change={change} own={own} />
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

/** One change: its mark, and what was done to what in the viewer's language. One that the page cannot say is the node's sentence, with its mark where the kind is known; one that it cannot say whole has that sentence beside it. */
function OneChange({ change: { said, fields }, own }: { change: ChangeLine; own: OwnWords }) {
  const { kinds } = useI18n().t.history
  if (fields === undefined) return <li lang="en">{said}</li>
  const saying = own.sayingOf(fields)
  const more = saying?.isWhole === true ? undefined : moreOf(said, fields)
  return (
    <li className="hs-change">
      <KindIcon kind={fields.kind} label={kinds[fields.kind]} />
      {saying === undefined ? (
        <span lang="en">{said}</span>
      ) : (
        <span>
          <b>{saying.name}</b>
          {saying.rest}
          {saying.aside === undefined ? null : <small>{saying.aside}</small>}
          {more === undefined ? null : <small lang="en">{more}</small>}
        </span>
      )}
    </li>
  )
}
