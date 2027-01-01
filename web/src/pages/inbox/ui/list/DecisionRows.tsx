import '@/i18n/areas/inboxPage'
import type { DecisionEntry, DecisionState, Me } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { since } from '@/i18n/since'
import { Icon } from '@/icons/Icon'
import { writeTail } from '@/api/writeFailure'
import { printable } from '@/shared/printable'
import { isOutcomeUnknown } from '@/shared/refusalCode'
import { PlainButton } from '@/shared/ui/plain-button'
import { behaviorOf, useOutbox, type KeptDecision } from '@/entities/outbox'
import { nextTryIn } from '../../model/nextTry'
import { isWaitingForSignIn, type PauseSaid } from '../../model/signInPause'
import { decidedKeyOf, teamLabelOf } from '../../model/decided'

/** How many decisions show before the rest fold away. */
const FOLD_AT = 6

/** What the node says about a decision it refused. A decision it holds and has not delivered is not told: it is on its way, and the owner has nothing to do. */
function StateDetail({ state }: { state: DecisionState }) {
  const { t } = useI18n()
  return state.kind === 'refused' ? <p className="decided-detail">{writeTail(t, 409, state.message, state.code)}</p> : null
}

const NAMED_PRIORITIES = ['highest', 'high', 'medium', 'low', 'deferred'] as const

/** The log's words for a priority decision: set, or cleared; a priority the page has no name for is told as the node kept it. */
function priorityLine(t: ReturnType<typeof useI18n>['t'], entry: DecisionEntry): string | null {
  if (entry.choice === undefined) return null
  if (entry.choice === 'none') return t.desk.recent.priorityCleared(entry.target)
  const named = NAMED_PRIORITIES.find((one) => one === entry.choice)
  return t.desk.recent.prioritySet(entry.target, named === undefined ? entry.choice : t.desk.recent.priorityNames[named])
}

/** The log's words for a decision that makes a ticket: that it is a new one, and its priority when it had one. */
function newTicketLine(t: ReturnType<typeof useI18n>['t'], entry: DecisionEntry): string {
  const named = NAMED_PRIORITIES.find((one) => one === entry.choice)
  return named === undefined ? t.desk.recent.newTicket : t.desk.recent.newTicketWith(t.desk.recent.priorityNames[named])
}

/** Whether a decision answered a request, which opens to be read: a priority and a new task answer none. */
const answersRequest = (entry: DecisionEntry): boolean => entry.kind === 'answer' || entry.kind === 'judge'

/** The log supplies the team and time, but the author is only available after opening the request. */
function DecisionTime({ at }: { at: string }) {
  const { fmt, locale, t } = useI18n()
  return (
    <>
      <span className="inbox-sign-mark" aria-hidden="true"><Icon name="handled" /></span>
      <time className="inbox-when" dateTime={at}>{since(at, { fmt, locale, justNow: t.time.justNow, yesterday: t.inboxPage.yesterday })}</time>
    </>
  )
}

/** The mark of a decision that was refused: one that may have taken effect is not told as one that did not go. */
function FailedTag({ code }: { code: string | undefined }) {
  const text = useI18n().t.inboxPage.decided
  return <span className="decided-tag tag-failed">{isOutcomeUnknown(code) ? text.unknown : text.failed}</span>
}

function DecidedRow({ entry, teamLabel, isOpen, onOpen }: { entry: DecisionEntry; teamLabel: string; isOpen: boolean; onOpen: (key: string) => void }) {
  const { t } = useI18n()
  const { state } = entry
  const isRefused = state.kind === 'refused'
  const title = entry.title ?? entry.target
  return (
    <li className={`decided${isRefused ? ' is-failed' : ''}${isOpen ? ' is-open' : ''}`}>
      <div className="decided-top">
        {answersRequest(entry) ? (
          <PlainButton look="bare" className="decided-title decided-open" aria-current={isOpen ? 'true' : undefined} onClick={() => onOpen(decidedKeyOf(entry.id))}>
            {title}
          </PlainButton>
        ) : (
          <span className="decided-title">{title}</span>
        )}
        <DecisionTime at={entry.decidedAt} />
      </div>
      <p className="decided-meta">
        <span>{teamLabel}</span>
        {entry.relayedFor === undefined || entry.relayedFor.label.trim() === '' ? null : <span>{t.desk.recent.answeredFor(entry.relayedFor.label)}</span>}
      </p>
      {state.kind === 'refused' ? <FailedTag code={state.code} /> : null}
      <p className="decided-answer">
        {entry.kind === 'prioritize' ? (
          <b>{priorityLine(t, entry)}</b>
        ) : entry.kind === 'createTicket' ? (
          <b>{newTicketLine(t, entry)}</b>
        ) : (
          <>
            {entry.choice === undefined ? null : <b>{t.desk.recent.chose(entry.choiceLabel ?? entry.choice)}</b>}
            {entry.choice !== undefined && entry.text !== '' ? ' ' : null}
            {entry.text}
          </>
        )}
      </p>
      <StateDetail state={state} />
    </li>
  )
}

/** A decision of this browser that the node has not taken: told as the other decisions are, at once, with nothing of how far it has got; only one that cannot go is said: that the node refused it, with its reason, and that discarding it gives the request back. Sending the same decision again would be refused again, so it is not offered. */
function KeptRow({ entry, teamLabel, saysPause }: { entry: KeptDecision; teamLabel: string; saysPause: boolean }) {
  const { t, fmt } = useI18n()
  const text = t.inboxPage.decided
  const outbox = useOutbox()
  const isFailed = entry.phase === 'failed'
  const retryLine = (when: string | null): string => (when === null ? text.retryingNow : text.retryingAt(when))
  const title = printable(entry.itemTitle)
  const isAnswer = entry.kind === 'answer'
  // A refusal that the page has words for is told in them (a task's priority, a new task); any other is told by what the node answered.
  const refusal = behaviorOf(entry).refusalOf(entry.status, entry.reason, entry.code)
  const refusalWords: Readonly<Record<string, string>> = entry.kind === 'ticket' ? t.desk.tray.ticketRefusals : t.desk.tray.priorityRefusals
  // Stryker disable next-line ConditionalExpression: the words indexed by no refusal are none, as the check says
  const failedReason = (refusal === undefined ? undefined : refusalWords[refusal]) ?? writeTail(t, entry.status, entry.reason, entry.code)
  return (
    <li className={`decided is-kept${isFailed ? ' is-failed' : ''}`}>
      <div className="decided-top">
        <span className="decided-title">{title}</span>
        <DecisionTime at={entry.createdAt} />
      </div>
      <p className="decided-meta"><span>{teamLabel}</span></p>
      {isFailed ? <FailedTag code={entry.code} /> : null}
      {isAnswer || entry.chosenLabel !== undefined ? (
        <p className="decided-answer">
          <b>{entry.chosenLabel === undefined ? text.commentOnly : t.desk.recent.chose(entry.chosenLabel)}</b>
          {entry.text === '' ? null : ` ${entry.text}`}
        </p>
      ) : null}
      {/* While the sign-in is gone no time is told (nothing is sent before it is back): a decision that waits alone says why, a group says it once at its head. */}
      {isWaitingForSignIn(outbox.isPaused, entry) ? (saysPause ? <p className="decided-detail">{text.signInEnded}</p> : null) : entry.phase === 'retrying' ? <p className="decided-detail">{retryLine(nextTryIn(entry, t, fmt.relative))}</p> : null}
      {isFailed ? (
        <>
          {isOutcomeUnknown(entry.code) ? null : <p className="decided-detail">{entry.isExpired === true ? text.expired : text.refusedLead}</p>}
          {entry.isExpired === true ? null : <p className="decided-detail">{failedReason}</p>}
          {isAnswer ? <p className="decided-detail">{entry.chosenLabel === undefined ? text.discardWordsNote : text.discardNote}</p> : null}
          <div className="decided-acts">
            <PlainButton look="primary" aria-label={text.discardFor(title)} onClick={() => outbox.discard(entry.id)}>
              {text.discard}
            </PlainButton>
          </div>
        </>
      ) : null}
    </li>
  )
}

interface DecisionRowsProps {
  me: Me
  kept: readonly KeptDecision[]
  entries: readonly DecisionEntry[]
  selected: string | undefined
  onOpen: (key: string) => void
  pause: PauseSaid
  isExpanded: boolean
  onExpand: () => void
}

export function DecisionRows({ me, kept, entries, selected, onOpen, pause, isExpanded, onExpand }: DecisionRowsProps) {
  const { t } = useI18n()
  const shown = isExpanded ? entries : entries.slice(0, Math.max(FOLD_AT - kept.length, 1))
  return (
    <>
      {pause.where !== 'head' ? null : <p className="decided-detail decided-pause" role="status">{t.inboxPage.decided.signInEnded}</p>}
      <ol className="decided-list">
        {kept.map((entry) => (
          <KeptRow key={entry.id} entry={entry} teamLabel={teamLabelOf(me, entry)} saysPause={pause.where === 'row'} />
        ))}
        {shown.map((entry) => (
          <DecidedRow key={entry.id} entry={entry} teamLabel={teamLabelOf(me, entry)} isOpen={selected === decidedKeyOf(entry.id)} onOpen={onOpen} />
        ))}
      </ol>
      {entries.length > shown.length ? (
        <PlainButton look="outline" className="decided-more" onClick={onExpand}>
          {t.desk.pile.showMore(entries.length - shown.length)}
        </PlainButton>
      ) : null}
    </>
  )
}
