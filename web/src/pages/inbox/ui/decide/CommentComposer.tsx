import '@/i18n/areas/pagePlaces'
import { useEffect, type KeyboardEvent } from 'react'
import type { SigningState } from '@/device/useDecide'
import { charactersOver } from '@/device/messageText'
import { useI18n } from '@/i18n'
import { printable } from '@/shared/printable'
import { isSendKey, sendKeyOf } from '@/shared/sendKey'
import { PlainButton } from '@/shared/ui/plain-button'
import { Textarea } from '@/shared/ui/textarea'
import type { Draft } from '@/entities/draft'
import type { DeskItem } from '@/entities/request'
import { actionsOf } from './actions'
import { sentTextOf } from '../../model/placedComment'
import { useInboxVoice } from './useInboxVoice'

interface CommentComposerProps {
  item: DeskItem
  draft: Draft
  signing: SigningState
  isHeld: boolean
  onChange: (change: Partial<Draft>) => void
  onSend: (asComment: boolean) => void
  id: string
  /** Takes the focus when it is drawn: after a place was picked in the page. */
  isFocused?: boolean | undefined
}

/**
 * The box to comment at the foot of the drawer: the draft's words (the same words as the box to decide), the place they are about when one is chosen, and Send a comment. A comment decides nothing;
 * it is sent as the box to decide sends one, signed on this device. Drawn only where a comment can be sent: a request that asks for a decision among options, on a device that can sign.
 * Cmd or Ctrl and Enter in the box sends the comment as its button does, and only when the button would: it never decides, whatever option is picked. A plain Enter is a
 * line break, and an Enter that confirms an IME conversion never sends.
 */
export function CommentComposer({ item, draft, signing, isHeld, onChange, onSend, id, isFocused = false }: CommentComposerProps) {
  const { t } = useI18n()
  const words = t.pagePlaces
  const box = t.desk.inbox.box
  // Talk's voice: what is heard goes into the words for the owner to read and send. Sending stops it first, on the desk.
  const voice = useInboxVoice(draft.text, item.key, (spoken) => onChange({ text: spoken }))
  const field = voice.ref
  useEffect(() => {
    if (isFocused) field.current?.focus()
  }, [isFocused, draft.place?.id])
  const actions = actionsOf(item, draft)
  if (!actions.hasComment || signing === 'not-added' || signing === 'unsupported') return null
  const isOver = charactersOver(sentTextOf(draft)) > 0
  const canSend = !isHeld && actions.isCommentReady
  const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>): void => {
    if (!isSendKey(event.nativeEvent)) return
    // The key is this box's, sent or not: the desk's keys must not read it as the box to decide's.
    event.preventDefault()
    if (canSend) onSend(true)
  }
  return (
    <div className="page-composer">
      {draft.place === undefined ? null : (
        <p className="page-composer-place">
          <span>{words.commentAbout(printable(draft.place.heading))}</span>
          <PlainButton look="ghost" onClick={() => onChange({ place: undefined })}>
            {words.dropPlace}
          </PlainButton>
        </p>
      )}
      <div className="page-composer-row">
        <label className="sr-only" htmlFor={id}>
          {words.commentLabel}
        </label>
        <Textarea
          id={id}
          ref={field}
          className="inbox-note"
          rows={2}
          value={draft.text}
          aria-invalid={isOver}
          onChange={(event) => {
            voice.onTyped(event.target.selectionStart)
            onChange({ text: event.target.value })
          }}
          onSelect={voice.onSelect}
          onKeyDown={onKeyDown}
        />
        {voice.mic}
        <PlainButton look="primary" title={box.withSendKey(box.comment, sendKeyOf())} disabled={!canSend} onClick={() => onSend(true)}>
          {box.comment}
        </PlainButton>
      </div>
      {voice.interim}
    </div>
  )
}
