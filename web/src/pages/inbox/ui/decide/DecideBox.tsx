import '@/i18n/areas/openRequest'
import '@/i18n/areas/pagePlaces'
import { Fragment, type ReactNode } from 'react'
import type { SigningState } from '@/device/useDecide'
import { useI18n } from '@/i18n'
import { charactersOver, MAX_MESSAGE_CHARACTERS } from '@/device/messageText'
import { sendKeyOf } from '@/shared/sendKey'
import { Checkbox } from '@/shared/ui/checkbox'
import { PlainButton } from '@/shared/ui/plain-button'
import { Info } from '@/shared/ui/info'
import { Textarea } from '@/shared/ui/textarea'
import { choiceAfterPress, type Draft, DraftStorageNote } from '@/entities/draft'
import type { DeskItem } from '@/entities/request'
import { actionsOf } from './actions'
import { CannotSign } from './CannotSign'
import { PlacePicker } from './PlacePicker'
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
  onSend: (asComment: boolean) => void
  /** The explanation is not the one the owner was shown: nothing sends until they have read it (picking and typing stay). */
  isHeld?: boolean
  /** The request's page, when it has one: the words may be about a place of it, and the option it recommends is marked as the page's, which picks nothing. */
  links?: PageLinks | undefined
}

/** What cannot be left out, marked beside its name. */
function RequiredMark() {
  const { t } = useI18n()
  return (
    <span className="inbox-required">
      <span aria-hidden="true">*</span>
      <span className="sr-only">{t.openRequest.required}</span>
    </span>
  )
}

/** The keys that work the box, behind an info; where there is no keyboard there is no info either. */
function AboutBox() {
  const { t } = useI18n()
  const text = t.desk.inbox.box
  return (
    <span className="inbox-keys">
      <Info label={t.openRequest.about}>{text.keys(sendKeyOf())}</Info>
    </span>
  )
}

/** The options of a request, each a toggle: pressing the chosen one again takes the choice back. What is chosen may open more under it (`underChosen`). */
function Options({ item, draft, onChange, recommendedByPage, underChosen }: { item: DeskItem; draft: Draft; onChange: (change: Partial<Draft>) => void; recommendedByPage: string | undefined; underChosen?: ReactNode }) {
  const { t } = useI18n()
  const text = t.desk.inbox.box
  return (
    <div className="inbox-options" role="group" aria-label={text.options}>
      {item.request.options.map((option, index) => (
        <Fragment key={option.key}>
          <label className={`inbox-option${draft.choice === option.key ? ' is-picked' : ''}`}>
            {/* A checkbox: pressing the chosen option again takes the choice back, and a screen reader says each option is chosen or not, as a toggle. */}
            <Checkbox className="sr-only" value={option.key} checked={draft.choice === option.key} onChange={() => onChange({ choice: choiceAfterPress(draft.choice, option.key) })} />
            <span className="inbox-option-key" aria-hidden="true">
              {index + 1}
            </span>
            <span className="inbox-option-body">
              <span className="inbox-option-name">
                {option.text}
                {option.isRecommended ? <span className="inbox-rec">{text.recommended}</span> : null}
                {option.key === recommendedByPage ? <span className="inbox-rec is-page">{t.pagePlaces.recommendsMark}</span> : null}
              </span>
              {option.detail === undefined ? null : <span className="inbox-option-detail">{option.detail}</span>}
            </span>
          </label>
          {draft.choice === option.key ? underChosen : null}
        </Fragment>
      ))}
    </div>
  )
}

/** The words to send, with what is said of them: whether they are kept, who takes them, and how far over the node's limit they are. */
function Words({ draft, itemKey, label, id, isRequired = false, about, onChange }: { draft: Draft; itemKey: string; label: string; id: string; isRequired?: boolean; about?: ReactNode; onChange: (change: Partial<Draft>) => void }) {
  const { t, fmt } = useI18n()
  const text = t.desk.inbox.box
  const overId = `${id}-over`
  const over = charactersOver(sentTextOf(draft))
  // Talk's voice: what is heard goes into the words for the owner to read and send. Sending (a button or the keys) stops it first, on the desk.
  const voice = useInboxVoice(draft.text, itemKey, (spoken) => onChange({ text: spoken }))
  return (
    <>
      <div className="inbox-label-row">
        <label className="inbox-note-label" htmlFor={id}>
          {label}
        </label>
        {isRequired ? <RequiredMark /> : null}
        {about}
      </div>
      <div className="inbox-note-row">
        <Textarea
          id={id}
          ref={voice.ref}
          className="inbox-note"
          rows={3}
          value={draft.text}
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
      <DraftStorageNote hasText={draft.text !== ''} />
      {draft.text === '' ? null : <p className="hint">{text.wordsCustody}</p>}
      {over > 0 ? (
        <p id={overId} className="hint is-over" role="status">
          {text.overLimit(fmt.integer(MAX_MESSAGE_CHARACTERS), fmt.integer(over))}
        </p>
      ) : null}
    </>
  )
}

/** The box to decide: the options, the words to send with them, and the button that sends. It is the options first where the request asks to decide among them: a comment alone is sent from the comments. */
export function DecideBox(props: DecideBoxProps) {
  return actionsOf(props.item, props.draft).hasComment ? <ChoiceFirstBox {...props} /> : <AnswerBox {...props} />
}

const placePickerOf = ({ item, draft, links, onChange }: DecideBoxProps): ReactNode => (links === undefined ? null : <PlacePicker links={links} place={draft.place} onChange={(place) => onChange({ place })} id={`item-decide-${item.key}-place`} />)

/** The box of a question, and of a request with no options: what is written is the answer, or a part of it. */
function AnswerBox(props: DecideBoxProps) {
  const { item, draft, signing, onChange, onSend, links, isHeld = false } = props
  const { t } = useI18n()
  const text = t.desk.inbox.box
  const { options } = item.request
  const actions = actionsOf(item, draft)
  const chosen = options.find((option) => option.key === draft.choice)
  const isQuestion = actions.primary === 'reply'
  const verb = isQuestion ? text.reply : text.decide
  const primaryText = chosen === undefined ? verb : isQuestion ? text.replyWith(chosen.text) : text.decideWith(chosen.text)
  return (
    <div className="inbox-box">
      {options.length === 0 ? null : <Options item={item} draft={draft} onChange={onChange} recommendedByPage={links?.recommended} />}
      {placePickerOf(props)}
      <Words draft={draft} itemKey={item.key} id={`note-${item.key}`} onChange={onChange} label={options.length === 0 ? t.desk.paper.noteLabelOpen : text.replyLabel} isRequired={options.length === 0} about={<AboutBox />} />
      {signing === 'not-added' || signing === 'unsupported' ? (
        <CannotSign signing={signing} org={item.view.org} />
      ) : (
        <div className="inbox-actions">
          <PlainButton look="primary" title={text.withSendKey(primaryText, sendKeyOf())} disabled={isHeld || !actions.isPrimaryReady} onClick={() => onSend(false)}>
            {primaryText}
          </PlainButton>
        </div>
      )}
    </div>
  )
}

/** The box that is the options first: the option chosen opens, under it, the words sent with the decision and Decide with it. */
function ChoiceFirstBox(props: DecideBoxProps) {
  const { item, draft, signing, onChange, onSend, links, isHeld = false } = props
  const { t } = useI18n()
  const text = t.desk.inbox.box
  const actions = actionsOf(item, draft)
  const chosen = item.request.options.find((option) => option.key === draft.choice)
  const canSign = signing !== 'not-added' && signing !== 'unsupported'
  const underChosen =
    chosen === undefined ? null : (
      <div className="inbox-chosen">
        {placePickerOf(props)}
        <Words draft={draft} itemKey={item.key} id={`note-${item.key}`} onChange={onChange} label={text.noteWithDecision} />
        {canSign ? (
          <div className="inbox-actions">
            <PlainButton look="primary" title={text.withSendKey(text.decideWith(chosen.text), sendKeyOf())} disabled={isHeld || !actions.isPrimaryReady} onClick={() => onSend(false)}>
              {text.decideWith(chosen.text)}
            </PlainButton>
          </div>
        ) : (
          <CannotSign signing={signing} org={item.view.org} />
        )}
      </div>
    )
  return (
    <div className="inbox-box is-choice-first">
      <div className="inbox-label-row">
        <span className="inbox-note-label">{text.options}</span>
        <RequiredMark />
        <AboutBox />
      </div>
      <Options item={item} draft={draft} onChange={onChange} recommendedByPage={links?.recommended} underChosen={underChosen} />
    </div>
  )
}
