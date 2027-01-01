import '@/i18n/areas/requestText'
import '@/i18n/areas/requestParts'
import '@/i18n/areas/pagePlaces'
import type { ReactNode } from 'react'
import type { SigningState } from '@/entities/device-key'
import { useI18n } from '@/i18n'
import { charactersOver } from '@/shared/messageText'
import { sendKeyOf } from '@/shared/sendKey'
import { Checkbox } from '@/shared/ui/checkbox'
import { PlainButton } from '@/shared/ui/plain-button'
import { Info } from '@/shared/ui/info'
import { Textarea } from '@/shared/ui/textarea'
import { useTextAtPress } from '@/shared/voice'
import { choiceAfterPress, type Draft } from '@/entities/draft'
import { AnswerDraftNotice, AnswerLimitNotice } from './AnswerNotices'
import type { DeskItem } from '@/entities/request'
import { actionsOf, type SendRequest } from './actions'
import { CannotSign } from './CannotSign'
import { DraftPlace, PlacePicker } from './PlacePicker'
import { sentTextOf } from '../../model/placedComment'
import type { PageLinks } from '../../model/pageLinks'
import { useInboxVoice } from './useInboxVoice'
import './decideBox.css'

interface DecideBoxProps {
  item: DeskItem
  draft: Draft
  /** Whether this device can sign the decision; when it cannot, the box says why and the way on instead of offering to send. While the list of devices could not be read it is not known, and a press says what the node answered. */
  signing: SigningState
  onChange: (change: Partial<Draft>) => void
  /** Sends what was picked and written. A comment alone is sent from the comments, not from here. */
  onSend: SendRequest
  /** The explanation is not the one the owner was shown: nothing sends until they have read it (picking and typing stay). */
  isHeld?: boolean
  /** Beside a page, the note and reason to add a device are visible before an option is picked. */
  showNote?: boolean
  /** The request's page, when it has one: the words may be about a place of it, and the option it recommends is marked as the page's, which picks nothing. */
  links?: PageLinks | undefined
}

/** The keys that work the box, behind an info; where there is no keyboard there is no info either. */
function AboutBox() {
  const { t } = useI18n()
  const text = t.requestText.box
  return (
    <span className="inbox-keys">
      <Info label={t.requestParts.about}>{text.keys(sendKeyOf())}</Info>
    </span>
  )
}

/** The options of a request, each a toggle: pressing the chosen one again takes the choice back. */
function Options({ item, draft, onChange, recommendedByPage }: { item: DeskItem; draft: Draft; onChange: (change: Partial<Draft>) => void; recommendedByPage: string | undefined }) {
  const { t } = useI18n()
  return (
    <div className="inbox-options" role="group" aria-label={t.desk.inbox.box.options}>
      {item.request.options.map((option) => (
        <label key={option.key} className={`inbox-option${draft.choice === option.key ? ' is-picked' : ''}`}>
          {/* A checkbox: pressing the chosen option again takes the choice back, and a screen reader says each option is chosen or not, as a toggle. */}
          <Checkbox className="sr-only" value={option.key} checked={draft.choice === option.key} onChange={() => onChange({ choice: choiceAfterPress(draft.choice, option.key) })} />
          <span className="inbox-option-mark" aria-hidden="true" />
          <span className="inbox-option-body">
            <span className="inbox-option-name">
              {option.text}
              {option.isRecommended ? <span className="inbox-rec">{t.requestParts.recommended}</span> : null}
              {option.key === recommendedByPage ? <span className="inbox-rec is-page">{t.pagePlaces.recommendsMark}</span> : null}
            </span>
            {option.detail === undefined ? null : <span className="inbox-option-detail">{option.detail}</span>}
          </span>
        </label>
      ))}
    </div>
  )
}

function useWords({ item, draft, onChange, onSend }: DecideBoxProps) {
  const voice = useInboxVoice(draft.text, item.key, (text) => onChange({ text }))
  const shown = { ...draft, text: voice.shown }
  return {
    voice,
    over: charactersOver(sentTextOf(shown)),
    actions: actionsOf(item, shown),
    submit: (text: string) => {
      if (!actionsOf(item, { ...draft, text }).isPrimaryReady) return
      if (text === draft.text) onSend(false)
      else onSend(false, text)
    },
  }
}

/** The words to send, with what is said of them: whether they are kept, who takes them, and how far over the node's limit they are. */
function Words({ draft, label, hint, id, isRequired = false, onChange, words }: { draft: Draft; words: ReturnType<typeof useWords>; label: string; /** What the empty field says. */ hint: string; id: string; isRequired?: boolean; onChange: (change: Partial<Draft>) => void }) {
  const { t } = useI18n()
  const text = t.requestText.box
  const overId = `${id}-over`
  const { over, voice } = words
  return (
    <>
      <div className="inbox-note-row">
        <Textarea
          id={id}
          ref={voice.ref}
          className="inbox-note"
          rows={1}
          aria-label={label}
          placeholder={hint}
          value={voice.shown}
          onFocus={voice.onFocus}
          onBlur={voice.onBlur}
          aria-required={isRequired}
          aria-invalid={over > 0}
          aria-describedby={over > 0 ? overId : undefined}
          onChange={(event) => {
            voice.onTyped(event.target.selectionStart)
            onChange({ text: event.target.value })
          }}
          onSelect={voice.onSelect}
        />
        {voice.mic}
      </div>
      {voice.interim}
      <AnswerDraftNotice hasText={draft.text !== ''} />
      {draft.text === '' ? null : <p className="hint">{text.wordsCustody}</p>}
      <AnswerLimitNotice id={overId} over={over} />
    </>
  )
}

/** The button that sends, and beside it the keys that work the box. It says what it does in one word; its name says with which option. */
function SendRow({ word, name, text, isDisabled, onPress }: { word: string; name: string; text: string; isDisabled: boolean; onPress: (text: string) => void }) {
  const { t } = useI18n()
  const { textAtClick, ...press } = useTextAtPress(text)
  return (
    <div className="inbox-send">
      <PlainButton look="primary" aria-label={name} title={t.requestText.box.withSendKey(name, sendKeyOf())} disabled={isDisabled} data-inbox-send {...press} onClick={(event) => onPress(textAtClick(event))}>
        {word}
      </PlainButton>
      <AboutBox />
    </div>
  )
}

/** The box to decide: the options, the words to send with them, and the button that sends. It is the options first where the request asks to decide among them: a comment alone is sent from the comments. */
export function DecideBox(props: DecideBoxProps) {
  return actionsOf(props.item, props.draft).hasComment ? <ChoiceFirstBox {...props} /> : <AnswerBox {...props} />
}

function placePickerOf({ item, draft, links, onChange }: DecideBoxProps, shownText: string): ReactNode {
  if (links === undefined) return draft.place !== undefined && shownText.trim() !== '' ? <DraftPlace place={draft.place} /> : null
  return <PlacePicker links={links} place={draft.place} onChange={(place) => onChange({ place })} id={`item-decide-${item.key}-place`} />
}

/** The box of a question, and of a request with no options: what is written is the answer, or a part of it. */
function AnswerBox(props: DecideBoxProps) {
  const { item, draft, signing, onChange, links, isHeld = false } = props
  const { t } = useI18n()
  const text = t.requestText.box
  const { options } = item.request
  const words = useWords(props)
  const { actions } = words
  const chosen = options.find((option) => option.key === draft.choice)
  const isQuestion = actions.primary === 'reply'
  const verb = isQuestion ? t.desk.inbox.box.reply : t.desk.inbox.box.decide
  const primaryText = chosen === undefined ? verb : isQuestion ? text.replyWith(chosen.text) : text.decideWith(chosen.text)
  return (
    <div className="inbox-box">
      {options.length === 0 ? null : <Options item={item} draft={draft} onChange={onChange} recommendedByPage={links?.recommended} />}
      {placePickerOf(props, words.voice.shown)}
      <Words draft={draft} words={words} id={`note-${item.key}`} onChange={onChange} label={options.length === 0 ? t.desk.paper.noteLabelOpen : text.replyLabel} hint={isQuestion ? t.requestParts.answer : t.requestParts.note} isRequired={options.length === 0} />
      {signing === 'not-added' || signing === 'unsupported' ? (
        <CannotSign signing={signing} org={item.view.org} />
      ) : (
        <SendRow word={verb} name={primaryText} isDisabled={isHeld || !actions.isPrimaryReady} text={words.voice.shown} onPress={words.submit} />
      )}
    </div>
  )
}

/** The box that is the options first: once one is chosen, the words sent with the decision come under them. */
function ChoiceFirstBox(props: DecideBoxProps) {
  const { item, draft, signing, onChange, links, isHeld = false } = props
  const { t } = useI18n()
  const text = t.requestText.box
  const words = useWords(props)
  const { actions } = words
  const chosen = item.request.options.find((option) => option.key === draft.choice)
  const canSign = signing !== 'not-added' && signing !== 'unsupported'
  return (
    <div className="inbox-box is-choice-first">
      <Options item={item} draft={draft} onChange={onChange} recommendedByPage={links?.recommended} />
      {chosen === undefined && !props.showNote ? null : (
        <div className="inbox-chosen">
          {placePickerOf(props, words.voice.shown)}
          <Words draft={draft} words={words} id={`note-${item.key}`} onChange={onChange} label={text.noteWithDecision} hint={t.requestParts.note} />
          {canSign ? null : <CannotSign signing={signing} org={item.view.org} />}
        </div>
      )}
      {canSign ? <SendRow word={t.desk.inbox.box.decide} name={chosen === undefined ? t.desk.inbox.box.decide : text.decideWith(chosen.text)} isDisabled={isHeld || !actions.isPrimaryReady} text={words.voice.shown} onPress={words.submit} /> : null}
    </div>
  )
}
