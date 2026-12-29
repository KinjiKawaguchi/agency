import '@/i18n/areas/requestParts'
import { useState } from 'react'
import { useI18n } from '@/i18n'
import { Checkbox } from '@/shared/ui/checkbox'
import { ConfirmDialog } from '@/shared/ui/confirm-dialog'
import { Info } from '@/shared/ui/info'
import type { Draft } from '@/entities/draft'
import type { DeskItem } from '@/entities/request'
import { sentTextOf } from '../../model/placedComment'
import { actionsOf } from './actions'
import './confirmSend.css'

export interface ConfirmSendProps {
  item: DeskItem
  draft: Draft
  /** Signs and sends; `skipNext` is whether the viewer asked not to be asked again. */
  onSend: (skipNext: boolean) => void
  onCancel: () => void
}

/** What is asked, and the word of the button that does it: a decision on an option, an answer, or a comment alone. */
function useQuestion(item: DeskItem, draft: Draft): { title: string; act: string } {
  const { t } = useI18n()
  const text = t.requestParts
  const { box } = t.desk.inbox
  const chosen = item.request.options.find((option) => option.key === draft.choice)
  const isReply = actionsOf(item, draft).primary === 'reply'
  if (chosen === undefined) return { title: text.askSend, act: isReply ? box.reply : item.request.options.length === 0 ? box.decide : box.comment }
  return isReply ? { title: text.askReplyWith(chosen.text), act: box.reply } : { title: text.askDecide(chosen.text), act: box.decide }
}

/**
 * What is about to be signed and sent, said back before the owner's key signs it; it cannot be taken back after. It can be turned off, here or in the settings. The focus starts on the button that
 * sends, so that the keys that asked for it go on: Enter sends; Escape cancels, and so does a press outside, for nothing is lost by leaving this question.
 */
export function ConfirmSend({ item, draft, onSend, onCancel }: ConfirmSendProps) {
  const { t } = useI18n()
  const text = t.requestParts
  const { title, act } = useQuestion(item, draft)
  const [skipNext, setSkipNext] = useState(false)
  // What is signed, the line of its place included: the owner reads back exactly the text.
  const note = sentTextOf(draft)
  const skip = (
    <label className="inbox-skip">
      <Checkbox checked={skipNext} onChange={(event) => setSkipNext(event.target.checked)} />
      <span>{text.skip}</span>
    </label>
  )
  return (
    <ConfirmDialog isOpen onClose={onCancel} title={title} words={{ confirm: act, cancel: t.desk.inbox.confirm.cancel, pending: '' }} onConfirm={() => onSend(skipNext)} isPending={false} choice={skip} look="default" isConfirmFirst isLeftOutside>
      {note === '' ? null : <p className="confirm-note">{note}</p>}
      <p className="confirm-final">
        {text.isFinal}
        <Info label={text.aboutSending}>{text.howSent}</Info>
      </p>
    </ConfirmDialog>
  )
}
