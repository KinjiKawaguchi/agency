import { useHasAskedToBeAdded, type SigningState } from '../../device/useDecide'
import { useI18n } from '../../i18n'
import { charactersOver, MAX_MESSAGE_CHARACTERS } from '../../device/messageText'
import { printable } from '../../shared/printable'
import { Link } from '@tanstack/react-router'
import { choiceAfterPress, type Draft } from '../drafts'
import { DraftStorageNote } from '../draftStorage'
import type { DeskItem } from '../items'
import { listKindOf } from './kinds'
import { sentTextOf } from './places/placedComment'
import { PlacePicker } from './places/PlacePicker'
import type { PageLinks } from './places/usePageLinks'
import { MISSING_ORGS_ID } from '../../device/missingOrgs'
import { useOrgLabel } from '../../device/orgLabel'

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
  /** The request's page, when the box is in the header beside it: the words may be about one of its places, and what it recommends is told apart from the options. */
  links?: PageLinks | undefined
}

/** What the buttons of the box offer for a request, from its kind and what the viewer has picked and written. */
export function actionsOf(item: DeskItem, draft: Draft): { primary: 'decide' | 'reply'; isPrimaryReady: boolean; hasComment: boolean; isCommentReady: boolean } {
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

/** The box to decide: the options, the words to send with them or alone, and the buttons. It comes before the posts, and is the same wherever it is drawn. */
// stand-in-ok(routing): no prefix is a box that is not the sheet's, which names its controls as they are
export function DecideBox({ item, draft, signing, onChange, onSend, idPrefix = '', isHeld = false, links }: DecideBoxProps) {
  const { t, fmt } = useI18n()
  const text = t.desk.inbox.box
  const { options } = item.request
  const actions = actionsOf(item, draft)
  const chosen = options.find((option) => option.key === draft.choice)
  const verb = actions.primary === 'reply' ? text.reply : text.decide
  const primaryText = chosen === undefined ? verb : actions.primary === 'reply' ? text.replyWith(chosen.text) : text.decideWith(chosen.text)
  const noteId = `${idPrefix}note-${item.key}`
  const overId = `${noteId}-over`
  const over = charactersOver(sentTextOf(draft))
  const isQuestion = actions.primary === 'reply'
  const author = item.drafter?.label ?? printable(item.request.from)
  // What the page recommends is only a key it said: it is told when it is one of the request's options, as the page's, and it picks nothing.
  const recommended = options.find((option) => option.key === links?.recommended)
  return (
    <div className="inbox-box">
      {recommended === undefined ? null : <p className="inbox-page-recommends">{t.desk.inbox.places.recommends(author, recommended.text)}</p>}
      {options.length === 0 ? null : (
        <div className="inbox-options" role="group" aria-label={text.options}>
          {options.map((option, index) => (
            <label key={option.key} className={`inbox-option${draft.choice === option.key ? ' is-picked' : ''}`}>
              {/* A checkbox: pressing the chosen option again takes the choice back, and a screen reader says each option is chosen or not, as a toggle. */}
              <input className="sr-only" type="checkbox" value={option.key} checked={draft.choice === option.key} onChange={() => onChange({ choice: choiceAfterPress(draft.choice, option.key) })} />
              <span className="inbox-option-key" aria-hidden="true">
                {index + 1}
              </span>
              <span className="inbox-option-body">
                <span className="inbox-option-name">
                  {option.text}
                  {option.isRecommended ? <span className="inbox-rec">{text.recommended}</span> : null}
                  {option === recommended ? <span className="inbox-rec is-page">{t.desk.inbox.places.recommendsMark}</span> : null}
                </span>
                {option.detail === undefined ? null : <span className="inbox-option-detail">{option.detail}</span>}
              </span>
            </label>
          ))}
        </div>
      )}
      {links === undefined ? null : <PlacePicker links={links} place={draft.place} onChange={(place) => onChange({ place })} id={`${noteId}-place`} />}
      <label className="inbox-note-label" htmlFor={noteId}>
        {options.length === 0 ? t.desk.paper.noteLabelOpen : isQuestion ? text.replyLabel : text.commentLabel(author)}
      </label>
      <textarea id={noteId} className="inbox-note" value={draft.text} aria-invalid={over > 0} aria-describedby={over > 0 ? overId : undefined} onChange={(event) => onChange({ text: event.target.value })} />
      <DraftStorageNote hasText={draft.text !== ''} />
      {draft.text === '' ? null : <p className="hint">{text.wordsCustody}</p>}
      {over > 0 ? (
        <p id={overId} className="hint is-over" role="status">
          {text.overLimit(fmt.integer(MAX_MESSAGE_CHARACTERS), fmt.integer(over))}
        </p>
      ) : null}
      {signing === 'not-added' || signing === 'unsupported' ? (
        <CannotSign signing={signing} org={item.view.org} />
      ) : (
        <>
          <div className="inbox-actions">
            <button className="btn primary" type="button" disabled={isHeld || !actions.isPrimaryReady} onClick={() => onSend(false)}>
              {primaryText}
            </button>
            {actions.hasComment ? (
              <button className="btn" type="button" disabled={isHeld || !actions.isCommentReady} onClick={() => onSend(true)}>
                {text.comment}
              </button>
            ) : null}
          </div>
          {!isQuestion && options.length > 0 && draft.choice === null ? <p className="hint">{text.needOption}</p> : null}
          <p className="hint inbox-keys">{text.keys}</p>
        </>
      )}
    </div>
  )
}
