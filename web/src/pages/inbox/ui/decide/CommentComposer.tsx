import '@/i18n/areas/requestText'
import '@/i18n/areas/pagePlaces'
import { useEffect, type KeyboardEvent } from 'react'
import type { SigningState } from '@/entities/device-key'
import { charactersOver } from '@/shared/messageText'
import { useI18n } from '@/i18n'
import '@/i18n/areas/requestParts'
import { printable } from '@/shared/printable'
import { isSendKey, sendKeyOf } from '@/shared/sendKey'
import { PlainButton } from '@/shared/ui/plain-button'
import { WriteBox, WriteField, WriteSend } from '@/shared/ui/write-box'
import { useTextAtPress } from '@/shared/voice'
import type { Draft } from '@/entities/draft'
import { AnswerDraftNotice, AnswerLimitNotice } from './AnswerNotices'
import type { DeskItem } from '@/entities/request'
import { actionsOf, type SendRequest } from './actions'
import { CannotSign } from './CannotSign'
import { embeddedQuoteOf, sentTextOf } from '../../model/placedComment'
import { useInboxVoice } from './useInboxVoice'
import './commentComposer.css'

interface CommentComposerProps {
  item: DeskItem
  draft: Draft
  signing: SigningState
  isHeld: boolean
  onChange: (change: Partial<Draft>) => void
  onSend: SendRequest
  id: string
  /** How many times it was asked for by what a comment is about (a place picked in the page, words chosen in the text); each takes the focus to it. */
  focusAsked?: number
  /** The quote and its trailing newline, as stored at the start of the draft. */
  quotePrefix?: string | undefined
  /** A section composer has the place and its information in its own first line. */
  isAtPlace?: boolean
  /** It is known that the team takes no words from this browser: whom it takes them from is then said under the box. */
  areWordsRefused?: boolean
}

/**
 * The box to comment at the foot of the drawer: the draft's words (the same words as the box to decide), the place they are about when one is chosen, and Send a comment. A comment decides nothing;
 * it is signed on this device. Drawn only where a comment can be sent: a request that asks for a decision among options. A device that cannot sign keeps the words, and is told why in the place of the button.
 * Cmd or Ctrl and Enter in the box sends the comment as its button does, and only when the button would: it never decides, whatever option is picked. A plain Enter is a
 * line break, and an Enter that confirms an IME conversion never sends.
 */
export function CommentComposer(props: CommentComposerProps) {
  return actionsOf(props.item, props.draft).hasComment ? <Composer {...props} /> : null
}

function Composer({ item, draft, signing, isHeld, onChange, onSend, id, focusAsked, quotePrefix, isAtPlace = false, areWordsRefused = false }: CommentComposerProps) {
  const { t } = useI18n()
  const words = t.pagePlaces
  const box = t.requestText.box
  // Talk's voice: what is heard goes into the words for the owner to read and send. Sending stops it first, on the desk.
  const quote = embeddedQuoteOf(draft.text, quotePrefix)
  const text = quote?.note ?? draft.text
  const withQuote = (words: string): string => quote === undefined ? words : quote.prefix + words
  const write = (words: string): void => onChange({ text: withQuote(words) })
  const voice = useInboxVoice(text, item.key, write)
  const field = voice.ref
  useEffect(() => {
    const box = field.current
    if (focusAsked === undefined || focusAsked === 0 || box === null) return
    box.focus()
    // What is written goes on after what is there.
    box.setSelectionRange(box.value.length, box.value.length)
  }, [focusAsked, field])
  const shown = { ...draft, text: withQuote(voice.shown) }
  const actions = actionsOf(item, shown)
  const over = charactersOver(sentTextOf(shown))
  const overId = `${id}-over`
  const reachesId = `${id}-reaches`
  const author = item.drafter?.label ?? printable(item.request.from)
  const canSign = signing !== 'not-added' && signing !== 'unsupported'
  const canSend = canSign && !isHeld && actions.isCommentReady && voice.shown.trim() !== ''
  const { textAtClick, ...press } = useTextAtPress(voice.shown)
  const submit = (note: string) => {
    const text = withQuote(note)
    if (!canSign || isHeld || note.trim() === '' || !actionsOf(item, { ...draft, text }).isCommentReady) return
    if (text === draft.text) onSend(true)
    else onSend(true, text)
  }
  const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>): void => {
    if (!isSendKey(event.nativeEvent)) return
    // The key is this box's, sent or not: the desk's keys must not read it as the box to decide's.
    event.preventDefault()
    if (!event.repeat) submit(voice.shown)
  }
  return (
    <div className="page-composer">
      {isAtPlace || draft.place === undefined ? null : (
        <p className="page-composer-place">
          <span>{words.commentAbout(printable(draft.place.heading))}</span>
          <PlainButton look="ghost" onClick={() => onChange({ place: undefined })}>
            {words.dropPlace}
          </PlainButton>
        </p>
      )}
      <p id={reachesId} className="sr-only">
        {words.commentReaches(author)}
      </p>
      {isAtPlace && !canSign ? <p className="hint is-over" role="status">{words.commentUnavailable}</p> : null}
      <WriteBox
        voice={voice.mic}
        send={canSign ? <WriteSend label={t.desk.inbox.box.comment} hint={box.withSendKey(t.desk.inbox.box.comment, sendKeyOf())} disabled={!canSend} data-inbox-send {...press} onClick={(event) => submit(textAtClick(event))} /> : null}
      >
        <WriteField
          id={id}
          ref={field}
          aria-label={words.commentLabel}
          placeholder={isAtPlace ? words.commentLabel : t.requestParts.commentTo(author)}
          value={voice.shown}
          onFocus={voice.onFocus}
          onBlur={voice.onBlur}
          aria-invalid={over > 0}
          aria-describedby={over > 0 ? `${reachesId} ${overId}` : reachesId}
          onChange={(event) => {
            voice.onTyped(event.target.selectionStart)
            write(event.target.value)
          }}
          onSelect={voice.onSelect}
          onKeyDown={onKeyDown}
        />
      </WriteBox>
      {voice.interim}
      <AnswerDraftNotice hasText={draft.text !== ''} />
      {!areWordsRefused || draft.text === '' ? null : <p className="hint">{box.wordsCustody}</p>}
      <AnswerLimitNotice id={overId} over={over} />
      {isAtPlace || canSign ? null : <CannotSign signing={signing} org={item.view.org} />}
    </div>
  )
}
