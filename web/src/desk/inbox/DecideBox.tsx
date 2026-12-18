import { Fragment, type ReactNode } from 'react'
import { useHasAskedToBeAdded, type SigningState } from '../../device/useDecide'
import { useI18n } from '../../i18n'
import { charactersOver, MAX_MESSAGE_CHARACTERS } from '../../device/messageText'
import { printable } from '../../shared/printable'
import { sendKeyOf } from '../../shared/sendKey'
import { Link } from '@tanstack/react-router'
import { choiceAfterPress, type Draft } from '../drafts'
import { DraftStorageNote } from '../draftStorage'
import type { DeskItem } from '../items'
import { listKindOf } from './kinds'
import { sentTextOf } from './places/placedComment'
import { MISSING_ORGS_ID } from '../../device/missingOrgs'
import { useOrgLabel } from '../../device/orgLabel'
import { useInboxVoice } from './useInboxVoice'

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

/** What the buttons of the box offer for a request, from its kind and what the viewer has picked and written. */
export function actionsOf(item: DeskItem, draft: Draft): { primary: 'decide' | 'reply'; isPrimaryReady: boolean; hasComment: boolean; isCommentReady: boolean; keySends: 'primary' | 'comment' } {
  const hasOptions = item.request.options.length > 0
  const isQuestion = listKindOf(item.request.kind) === 'question'
  // What is written goes to the node as one text, with a decision or alone, the line of its place included: past the node's limit it cannot be sent either way.
  const over = charactersOver(sentTextOf(draft))
  const hasText = draft.text.trim() !== '' && over === 0
  const hasChoice = draft.choice !== null
  return {
    primary: isQuestion ? 'reply' : 'decide',
    // A decision on a request with options needs one picked; a reply is a pick or words; a request with no options is answered with words.
    isPrimaryReady: over === 0 && (isQuestion ? hasChoice || hasText : hasOptions ? hasChoice : hasText),
    // A comment decides nothing: it is a second way to send what was written, on a request that has options and asks for a decision.
    hasComment: !isQuestion && hasOptions,
    isCommentReady: hasText,
    // What Cmd or Ctrl and Enter sends, as the button that says so would: words with no option picked, where a comment can be sent, are a comment; anything else is the
    // main button's. Each sends only when its button is ready.
    keySends: !isQuestion && hasOptions && !hasChoice ? 'comment' : 'primary',
  }
}

function CannotSign({ signing, org }: { signing: 'not-added' | 'unsupported'; org: string }) {
  const { t } = useI18n()
  const words = t.desk.paper.cannotSign
  const labelOf = useOrgLabel()
  const hasAsked = useHasAskedToBeAdded()
  const sentence = signing === 'unsupported' ? words.unsupported : hasAsked ? words.asked(labelOf(org)) : words.promptIn(labelOf(org))
  return (
    <div className="doc-cannot-sign" role="status">
      <p>{sentence}</p>
      {signing === 'not-added' ? (
        <Link className="btn primary" to="/settings" search={{ item: 'browsers' }} hash={MISSING_ORGS_ID}>
          {hasAsked ? words.askedHow : words.add}
        </Link>
      ) : null}
    </div>
  )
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
        <textarea
          id={id}
          ref={voice.ref}
          className="inbox-note"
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
            <button className="btn primary" type="button" title={actions.keySends === 'primary' ? text.withSendKey(primaryText, sendKeyOf()) : undefined} disabled={isHeld || !actions.isPrimaryReady} onClick={() => onSend(false)}>
              {primaryText}
            </button>
            {actions.hasComment ? (
              <button className="btn" type="button" title={actions.keySends === 'comment' ? text.withSendKey(text.comment, sendKeyOf()) : undefined} disabled={isHeld || !actions.isCommentReady} onClick={() => onSend(true)}>
                {text.comment}
              </button>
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
            <button className="btn primary" type="button" title={text.withSendKey(text.decideWith(chosen.text), sendKeyOf())} disabled={isHeld || !actions.isPrimaryReady} onClick={() => onSend(false)}>
              {text.decideWith(chosen.text)}
            </button>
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
