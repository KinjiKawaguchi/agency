import '@/i18n/areas/inboxPage'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { useState } from 'react'
import type { DecisionEntry, DecisionState, Me } from '@/api/clientApi'
import { useApi } from '@/api/context'
import { failureText } from '@/api/failure'
import { decisionsQuery } from '@/api/queries'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { writeTail } from '@/api/writeFailure'
import { errorOf } from '@/reading/reading'
import { useRead } from '@/reading/useRead'
import { printable } from '@/shared/printable'
import { PlainButton } from '@/shared/ui/plain-button'
import type { KeptDecision } from '@/outbox/entry'
import { behaviorOf } from '@/outbox/kinds'
import { nextTryIn } from '@/outbox/nextTry'
import { useOutbox } from '@/outbox/OutboxProvider'
import { isWaitingForSignIn, pauseSaid } from '@/outbox/signInPause'
import { isCovered, needleOf, type Conditions } from '../../model/conditions'
import { GroupHead } from './GroupHead'
import { decidedKeyOf, teamLabelOf } from '../../model/decided'

/** How many decisions show before the rest fold away. */
const FOLD_AT = 6

/** What the node says about a decision it refused. A decision it holds and has not delivered is not told: it is on its way, and the owner has nothing to do. */
function StateDetail({ state }: { state: DecisionState }) {
  const { t } = useI18n()
  return state.kind === 'refused' ? <p className="decided-detail">{writeTail(t, 409, state.message)}</p> : null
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

function DecidedRow({ entry, teamLabel, isOpen, onOpen }: { entry: DecisionEntry; teamLabel: string; isOpen: boolean; onOpen: (key: string) => void }) {
  const { t, fmt } = useI18n()
  const isRefused = entry.state.kind === 'refused'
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
        {isRefused ? <span className="decided-tag tag-failed">{t.inboxPage.decided.failed}</span> : null}
      </div>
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
      <StateDetail state={entry.state} />
      <p className="decided-meta">
        <span>{teamLabel}</span>
        {entry.relayedFor === undefined || entry.relayedFor.label.trim() === '' ? null : <span>{t.desk.recent.answeredFor(entry.relayedFor.label)}</span>}
        <time dateTime={entry.decidedAt}>{fmt.relative(entry.decidedAt, t.time.justNow)}</time>
      </p>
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
        {isFailed ? <span className="decided-tag tag-failed">{text.failed}</span> : null}
      </div>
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
          <p className="decided-detail">{entry.isExpired === true ? text.expired : text.refusedLead}</p>
          {entry.isExpired === true ? null : <p className="decided-detail">{failedReason}</p>}
          {isAnswer ? <p className="decided-detail">{entry.chosenLabel === undefined ? text.discardWordsNote : text.discardNote}</p> : null}
          <div className="decided-acts">
            <PlainButton look="primary" aria-label={text.discardFor(title)} onClick={() => outbox.discard(entry.id)}>
              {text.discard}
            </PlainButton>
          </div>
        </>
      ) : null}
      <p className="decided-meta">
        <span>{teamLabel}</span>
        <time dateTime={entry.createdAt}>{fmt.relative(entry.createdAt, t.time.justNow)}</time>
      </p>
    </li>
  )
}

/** Whether a kept decision meets the conditions: the same as a decision of the log, and one that cannot go stays in sight. */
function keptMeetsConditions(me: Me, entry: KeptDecision, conditions: Conditions): boolean {
  if (entry.phase === 'failed') return true
  if (conditions.kind !== 'all' || !isCovered(conditions, { org: entry.org, team: entry.team })) return false
  const needle = needleOf(conditions.query)
  // Stryker disable next-line ConditionalExpression,StringLiteral: an empty needle is in every text, so this line only spares building it
  if (needle === '') return true
  return [entry.itemTitle, entry.chosenLabel ?? '' /* stand-in-ok(optional): a decision with words only has no option chosen */, entry.text, teamLabelOf(me, entry)].join('\n').toLowerCase().includes(needle)
}

/**
 * Whether a decision of the log meets the conditions the inbox is narrowed by. The log does not say which kind a request was or who raised it, so a
 * kind that is asked for leaves the decisions that went through out, and of the filter only an org or a team covers one: a person does not.
 */
function meetsConditions(me: Me, entry: DecisionEntry, conditions: Conditions): boolean {
  // A decision that did not get through (refused) stays in sight whatever narrows the list.
  if (entry.state.kind === 'refused') return true
  if (conditions.kind !== 'all' || !isCovered(conditions, { org: entry.org, team: entry.team })) return false
  const needle = needleOf(conditions.query)
  // Stryker disable next-line ConditionalExpression,StringLiteral: an empty needle is in every text, so this line only spares building it
  if (needle === '') return true
  return [entry.title ?? entry.target, entry.choiceLabel ?? entry.choice ?? '' /* stand-in-ok(optional): a decision may carry text only */, entry.text, teamLabelOf(me, entry)].join('\n').toLowerCase().includes(needle)
}

interface RecentDecisionsProps {
  me: Me
  /** What narrows the inbox: the decisions shown are the ones that meet it. */
  conditions: Conditions
  /** Whether the viewer folded or unfolded the group, which then holds; nothing until they have. */
  isFolded: boolean | undefined
  onFold: (isFolded: boolean) => void
  /** The key of what is open beside the list: a decision opened from here is marked. */
  selected: string | undefined
  /** Opens a decision by its key, to read the request it answered. */
  onOpen: (key: string) => void
}

/** What was handled: the decisions made lately, with where each one stands. The answered requests have left the list, and these are folded under their name at its end. */
export function RecentDecisions({ me, conditions, isFolded, onFold, selected, onOpen }: RecentDecisionsProps) {
  const { t } = useI18n()
  const api = useApi()
  const log = useRead(decisionsQuery(api))
  const [isExpanded, setIsExpanded] = useState(false)
  const outbox = useOutbox()
  if (log.status === 'unreadable') return <p className="muted" role="alert">{t.desk.recent.unavailable(failureText(t, errorOf(log.failures)))}</p>
  if (log.status !== 'complete') return <Loading quiet><Skeleton kind="box" /></Loading>
  // A decision kept here is in the log as soon as the node takes it: it is told once, as the kept one while it is kept.
  // A task's priority or a new task is told only when it cannot go: while it is on its way the page shows nothing of it. A message that did not go is told in its conversation.
  const kept = outbox.entries.filter((entry): entry is KeptDecision => entry.kind !== 'message' && (entry.kind === 'answer' || entry.phase === 'failed') && keptMeetsConditions(me, entry, conditions))
  const keptIds = new Set(outbox.entries.map((entry) => entry.id))
  const entries = log.value.entries.filter((entry) => !keptIds.has(entry.id) && meetsConditions(me, entry, conditions))
  const count = kept.length + entries.length
  if (count === 0) return null
  const pause = pauseSaid(outbox.isPaused, kept)
  // Until the viewer folds or unfolds it the group is folded, but for two that open it: a decision of this browser that cannot go or waits to be sent again, and the decision that is open beside the list.
  const isStuck = kept.some((entry) => entry.phase !== 'sending') || pause.where !== 'none'
  const holdsOpen = entries.some((entry) => decidedKeyOf(entry.id) === selected)
  // While words are searched the group is open, as the groups of requests are.
  const isShut = (isFolded ?? !(isStuck || holdsOpen)) && needleOf(conditions.query) === ''
  const hasFailed = kept.some((entry) => entry.phase === 'failed') || entries.some((entry) => entry.state.kind === 'refused')
  const shown = isExpanded ? entries : entries.slice(0, Math.max(FOLD_AT - kept.length, 1))
  return (
    <section className="recent" aria-label={t.inboxPage.decided.title}>
      <GroupHead mark={<Icon name="handled" />} label={t.inboxPage.decided.title} count={count} isFolded={isShut} onToggle={() => onFold(!isShut)}>
        {isShut && hasFailed ? <span className="decided-tag tag-failed">{t.inboxPage.decided.failed}</span> : null}
      </GroupHead>
      {isShut || pause.where !== 'head' ? null : <p className="decided-detail decided-pause" role="status">{t.inboxPage.decided.signInEnded}</p>}
      {isShut ? null : (
      <ol className="decided-list">
        {kept.map((entry) => (
          <KeptRow key={entry.id} entry={entry} teamLabel={teamLabelOf(me, entry)} saysPause={pause.where === 'row'} />
        ))}
        {shown.map((entry) => (
          <DecidedRow key={entry.id} entry={entry} teamLabel={teamLabelOf(me, entry)} isOpen={selected === decidedKeyOf(entry.id)} onOpen={onOpen} />
        ))}
      </ol>
      )}
      {!isShut && entries.length > shown.length ? (
        <PlainButton look="outline" className="decided-more" onClick={() => setIsExpanded(true)}>
          {t.desk.pile.showMore(entries.length - shown.length)}
        </PlainButton>
      ) : null}
    </section>
  )
}
