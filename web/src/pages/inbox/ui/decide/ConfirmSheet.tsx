import { useState } from 'react'
import { useI18n } from '@/i18n'
import { printable } from '@/shared/printable'
import type { Draft } from '@/entities/draft'
import type { DeskItem } from '@/entities/request'
import { DecideSheet } from '@/shared/sheet'
import { sentTextOf } from '../../model/placedComment'

interface ConfirmSheetProps {
  item: DeskItem
  draft: Draft
  /** The team's name as the inbox tags it. */
  place: string
  /** Signs and sends; `skipNext` is whether the viewer asked not to be asked again. */
  onSend: (skipNext: boolean) => void
  onCancel: () => void
}

/** What is about to be signed and sent, said back before the owner's key signs it; it cannot be taken back after. It can be turned off, here or in the settings. */
export function ConfirmSheet({ item, draft, place, onSend, onCancel }: ConfirmSheetProps) {
  const { t } = useI18n()
  const text = t.desk.inbox.confirm
  const [skipNext, setSkipNext] = useState(false)
  const chosen = item.request.options.find((option) => option.key === draft.choice)
  // What is signed, the line of its place included: the owner reads back exactly the text.
  const note = sentTextOf(draft)
  return (
    <DecideSheet title={text.title} onClose={onCancel}>
      <div className="inbox-summary-box">
        <strong>{printable(item.request.title)}</strong>
        <span className="small">{place}</span>
        <span>{chosen === undefined ? text.commentOnly : text.chose(chosen.text)}</span>
        {note === '' ? null : <span className="small">{text.note(note)}</span>}
      </div>
      <p className="hint">{text.hint}</p>
      <label className="inbox-skip">
        <input type="checkbox" checked={skipNext} onChange={(event) => setSkipNext(event.target.checked)} />
        <span>{text.skip}</span>
      </label>
      <div className="inbox-actions">
        <button type="button" className="btn primary" data-autofocus onClick={() => onSend(skipNext)}>
          {text.send}
        </button>
        <button type="button" className="btn" onClick={onCancel}>
          {text.cancel}
        </button>
      </div>
    </DecideSheet>
  )
}
