import { Fragment, type ReactNode } from 'react'
import type { SigningState } from '@/device/useDecide'
import { useI18n } from '@/i18n'
import { charactersOver, MAX_MESSAGE_CHARACTERS } from '@/device/messageText'
import { printable } from '@/shared/printable'
import { sendKeyOf } from '@/shared/sendKey'
import { PlainButton } from '@/shared/ui/plain-button'
import { Textarea } from '@/shared/ui/textarea'
import { choiceAfterPress, type Draft, DraftStorageNote } from '@/entities/draft'
import type { DeskItem } from '@/entities/request'
import { sentTextOf } from '../../model/placedComment'
import { actionsOf } from './actions'
import { CannotSign } from './CannotSign'
import { useInboxVoice } from './useInboxVoice'
import './decideBox.css'

interface DecideBoxProps {
  item: DeskItem
  draft: Draft
  /** Whether this device can sign the decision; when it cannot, the box says why and the way on instead of offering to send. While the list of devices could not be read it is not known, and a press says what the node answered. */
  signing: SigningState
  onChange: (change: Partial<Draft>) => void
  /** Sends what was picked and written as it is, or as a comment only (what was picked is left out). */
  onSend: (asComment: boolean) => void
  /** The explanation is not the one the owner was shown: nothing sends until they have read it (picking and typing stay). */
  isHeld?: boolean
  /** Tells this box from another of the same request (the one in the sheet), whose controls must not share ids with it. */
  idPrefix?: string
  /** The option the request's page recommends, when the box is in the header beside the page, and its mark: it is told on that option only, and picks nothing. */
  recommended?: { key: string; mark: string } | undefined
  /** What comes before the words, when the box is beside the request's page: which place of it the words are about. */
  beforeNote?: ReactNode
  /**
   * Whether a comment without a decision is sent from the request's thread, not from this box (the menu to decide beside a request's page). Then, on a request that asks to decide among options, the
   * box is the options first: the words and Decide open under the option chosen, and close when it is taken back.
   */
  isCommentInThread?: boolean
}

/** The options of a request, each a toggle: pressing the chosen one again takes the choice back. What is chosen may open more under it (`underChosen`). */
function Options({ item, draft, onChange, pageRecommends, underChosen }: { item: DeskItem; draft: Draft; onChange: (change: Partial<Draft>) => void; pageRecommends: DecideBoxProps['recommended']; underChosen?: ReactNode }) {
  const { t } = useI18n()
  const text = t.desk.inbox.box
  return (
    <div className="inbox-options" role="group" aria-label={text.options}>
      {item.request.options.map((option, index) => (
        <Fragment key={option.key}>
          <label className={`inbox-option${draft.choice === option.key ? ' is-picked' : ''}`}>
            {/* A checkbox: pressing the chosen option again takes the choice back, and a screen reader says each option is chosen or not, as a toggle. */}
            <input className="sr-only" type="checkbox" value={option.key} checked={draft.choice === option.key} onChange={() => onChange({ choice: choiceAfterPress(draft.choice, option.key) })} />
            <span className="inbox-option-key" aria-hidden="true">
              {index + 1}
            </span>
            <span className="inbox-option-body">
              <span className="inbox-option-name">
                {option.text}
                {option.isRecommended ? <span className="inbox-rec">{text.recommended}</span> : null}
                {option.key === pageRecommends?.key ? <span className="inbox-rec is-page">{pageRecommends.mark}</span> : null}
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

/** The words to send, with what is said of them: where they are kept, who takes them, and how far over the node's limit they are. */
function Words({ draft, itemKey, label, id, onChange }: { draft: Draft; itemKey: string; label: string; id: string; onChange: (change: Partial<Draft>) => void }) {
  const { t, fmt } = useI18n()
  const text = t.desk.inbox.box
  const overId = `${id}-over`
  const over = charactersOver(sentTextOf(draft))
  // Talk's voice: what is heard goes into the words for the owner to read and send. Sending (a button or the keys) stops it first, on the desk.
  const voice = useInboxVoice(draft.text, itemKey, (spoken) => onChange({ text: spoken }))
  return (
    <>
      <label className="inbox-note-label" htmlFor={id}>
        {label}
      </label>
      <div className="inbox-note-row">
        <Textarea
          id={id}
          ref={voice.ref}
          className="inbox-note"
          rows={3}
          value={draft.text}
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

/** What a box is drawn with, its controls' prefix settled. */
type BoxProps = DecideBoxProps & { idPrefix: string }

/** The box to decide: the options, the words to send with them or alone, and the buttons. It comes before the posts, and is the same wherever it is drawn. */
export function DecideBox(props: DecideBoxProps) {
  // stand-in-ok(routing): no prefix is a box that is not the sheet's, which names its controls as they are
  const box: BoxProps = { ...props, idPrefix: props.idPrefix ?? '' }
  if (props.isCommentInThread === true && actionsOf(props.item, props.draft).hasComment) return <ChoiceFirstBox {...box} />
  return <WholeBox {...box} />
}

/** The box with the options, the words and both buttons: the words go with the decision, or alone as a comment. */
function WholeBox({ item, draft, signing, onChange, onSend, idPrefix, isHeld = false, recommended: pageRecommends, beforeNote }: BoxProps) {
  const { t } = useI18n()
  const text = t.desk.inbox.box
  const { options } = item.request
  const actions = actionsOf(item, draft)
  const chosen = options.find((option) => option.key === draft.choice)
  const isQuestion = actions.primary === 'reply'
  const verb = isQuestion ? text.reply : text.decide
  const primaryText = chosen === undefined ? verb : isQuestion ? text.replyWith(chosen.text) : text.decideWith(chosen.text)
  const author = item.drafter?.label ?? printable(item.request.from)
  return (
    <div className="inbox-box">
      {options.length === 0 ? null : <Options item={item} draft={draft} onChange={onChange} pageRecommends={pageRecommends} />}
      {beforeNote}
      <Words draft={draft} itemKey={item.key} id={`${idPrefix}note-${item.key}`} onChange={onChange} label={options.length === 0 ? t.desk.paper.noteLabelOpen : isQuestion ? text.replyLabel : text.commentLabel(author)} />
      {signing === 'not-added' || signing === 'unsupported' ? (
        <CannotSign signing={signing} org={item.view.org} />
      ) : (
        <>
          <div className="inbox-actions">
            <PlainButton look="primary" title={actions.keySends === 'primary' ? text.withSendKey(primaryText, sendKeyOf()) : undefined} disabled={isHeld || !actions.isPrimaryReady} onClick={() => onSend(false)}>
              {primaryText}
            </PlainButton>
            {actions.hasComment ? (
              <PlainButton look="outline" title={actions.keySends === 'comment' ? text.withSendKey(text.comment, sendKeyOf()) : undefined} disabled={isHeld || !actions.isCommentReady} onClick={() => onSend(true)}>
                {text.comment}
              </PlainButton>
            ) : null}
          </div>
          {!isQuestion && options.length > 0 && draft.choice === null ? <p className="hint">{text.needOption}</p> : null}
          <p className="hint inbox-keys">{text.keys(sendKeyOf())}</p>
        </>
      )}
    </div>
  )
}

/** The box that is the options first: the option chosen opens, under it, the words sent with the decision and Decide with it. A comment alone is the thread's. */
function ChoiceFirstBox({ item, draft, signing, onChange, onSend, idPrefix, isHeld = false, recommended: pageRecommends, beforeNote }: BoxProps) {
  const { t } = useI18n()
  const text = t.desk.inbox.box
  const actions = actionsOf(item, draft)
  const chosen = item.request.options.find((option) => option.key === draft.choice)
  const canSign = signing !== 'not-added' && signing !== 'unsupported'
  const underChosen =
    chosen === undefined ? null : (
      <div className="inbox-chosen">
        {beforeNote}
        <Words draft={draft} itemKey={item.key} id={`${idPrefix}note-${item.key}`} onChange={onChange} label={text.noteWithDecision} />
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
      <Options item={item} draft={draft} onChange={onChange} pageRecommends={pageRecommends} underChosen={underChosen} />
      <p className="hint inbox-keys">{text.keys(sendKeyOf())}</p>
    </div>
  )
}
