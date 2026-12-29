import { useState } from 'react'
import { useI18n } from '@/i18n'
import { printable } from '@/shared/printable'
import { Checkbox } from '@/shared/ui/checkbox'
import { ConfirmDialog } from '@/shared/ui/confirm-dialog'
import type { Draft } from '@/entities/draft'
import type { DeskItem } from '@/entities/request'
import { sentTextOf } from '../../model/placedComment'

export interface ConfirmSendProps {
  item: DeskItem
  draft: Draft
  /** The team's name as the inbox tags it. */
  place: string
  /** Signs and sends; `skipNext` is whether the viewer asked not to be asked again. */
  onSend: (skipNext: boolean) => void
  onCancel: () => void
}

/**
 * What is about to be signed and sent, said back before the owner's key signs it; it cannot be taken back after. It can be turned off, here or in the settings. The focus starts on the button that
 * sends, so that the keys that asked for it go on: Enter sends; Escape cancels, and so does a press outside, for nothing is lost by leaving this question.
 */
export function ConfirmSend({ item, draft, place, onSend, onCancel }: ConfirmSendProps) {
  const { t } = useI18n()
  const text = t.desk.inbox.confirm
  const [skipNext, setSkipNext] = useState(false)
  const chosen = item.request.options.find((option) => option.key === draft.choice)
  // What is signed, the line of its place included: the owner reads back exactly the text.
  const note = sentTextOf(draft)
  const skip = (
    <label className="inbox-skip">
      <Checkbox checked={skipNext} onChange={(event) => setSkipNext(event.target.checked)} />
      <span>{text.skip}</span>
    </label>
  )
  return (
    <ConfirmDialog isOpen onClose={onCancel} title={text.title} words={{ confirm: text.send, cancel: text.cancel, pending: '' }} onConfirm={() => onSend(skipNext)} isPending={false} choice={skip} look="default" isConfirmFirst isLeftOutside>
      <div className="inbox-summary-box">
        <strong>{printable(item.request.title)}</strong>
        <span className="small">{place}</span>
        <span>{chosen === undefined ? text.commentOnly : text.chose(chosen.text)}</span>
        {note === '' ? null : <span className="small inbox-post-text">{text.note(note)}</span>}
      </div>
      <p className="hint">{text.hint}</p>
    </ConfirmDialog>
  )
}
