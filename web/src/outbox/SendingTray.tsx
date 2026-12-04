import { Link } from '@tanstack/react-router'
import { useI18n } from '../i18n'
import { Icon } from '../icons/Icon'
import { writeTail } from '../api/writeFailure'
import { printable } from '../shared/printable'
import { MESSAGE_ANCHOR, type KeptMessage, type OutboxEntry } from './entry'
import { behaviorOf } from './kinds'
import { nextTryIn } from './nextTry'
import { useOutbox } from './OutboxProvider'
import './tray.css'
import '../i18n/areas/core'

/** How many decisions are listed before the rest are counted. */
const LISTED = 4

/**
 * A message whose sending stopped, told from anywhere: the agent, that it was not sent, and the way to its conversation, scrolled to the message. The buttons to send it again
 * or discard it are in the conversation and nowhere else: the row leaves when it is done there.
 */
function MessageRow({ entry }: { entry: KeptMessage }) {
  const { t } = useI18n()
  const label = printable(entry.agentLabel)
  return (
    <li className="tray-entry is-failed tray-pointer">
      <Link className="tray-open" to="/talk/$org/$team/$talkWith" params={{ org: entry.org, team: entry.team, talkWith: entry.talkWith }} hash={`${MESSAGE_ANCHOR}${entry.id}`}>
        <span className="tray-title">{label}</span>
        <span className="tray-state">{t.desk.tray.notSent}</span>
        <span className="tray-go" title={t.icons.words.open}>
          <Icon name="open" />
          <span className="sr-only">{t.icons.words.open}</span>
        </span>
      </Link>
    </li>
  )
}

function Entry({ entry }: { entry: OutboxEntry }) {
  if (entry.kind === 'message') return <MessageRow entry={entry} />
  return <DecisionRow entry={entry} />
}

function DecisionRow({ entry }: { entry: Exclude<OutboxEntry, KeptMessage> }) {
  const { t, fmt } = useI18n()
  const text = t.desk.tray
  const outbox = useOutbox()
  const retry = nextTryIn(entry, t, fmt.relative)
  const title = printable(entry.itemTitle)
  // A refusal that the page has words for is told in them; any other is told by what the node answered, with the node's own sentence only for a 400 and a 409.
  const refusal = behaviorOf(entry).refusalOf(entry.status, entry.reason)
  const words: Readonly<Record<string, string>> = entry.kind === 'ticket' ? text.ticketRefusals : text.priorityRefusals
  const refusalWords = refusal === undefined ? undefined : words[refusal]
  const failedReason = refusalWords ?? writeTail(t, entry.status, entry.reason ?? '' /* stand-in-ok(optional): a stopped send carries the reason the node gave; without one a refusal says only that it was not accepted */)
  // A decision the node refused would be refused again as it is: the row says the node refused it, with what it answered, and offers only to discard it. A message keeps its words and its send again.
  const isRefusedDecision = entry.phase === 'failed'
  return (
    <li className={`tray-entry is-${entry.phase}`}>
      <span className="tray-title">{title}</span>
      {entry.chosenLabel === undefined ? null : <span className="tray-chose">{t.desk.recent.chose(entry.chosenLabel)}</span>}
      <span className="tray-state">{entry.phase === 'sending' ? text.sending : entry.phase === 'retrying' ? text.retrying(retry) : t.desk.inbox.decided.refusedLead}</span>
      {entry.phase === 'retrying' ? <span className="tray-reason muted">{writeTail(t, entry.status, entry.reason ?? '' /* stand-in-ok(optional): a try that did not take carries what the node or the browser said; without it the line says only that the node did not answer */)}</span> : null}
      {isRefusedDecision ? <span className="tray-reason muted">{failedReason}</span> : null}
      {entry.phase === 'sending' ? null : (
        <span className="tray-actions">
          {isRefusedDecision ? null : (
            <button className="btn small" type="button" aria-label={text.sendAgainFor(title)} onClick={() => outbox.sendAgain(entry.id)}>
              {text.sendAgain}
            </button>
          )}
          {entry.phase === 'failed' ? (
            <button className="btn small" type="button" aria-label={text.discardFor(title)} onClick={() => outbox.discard(entry.id)}>
              {text.discard}
            </button>
          ) : null}
        </span>
      )}
    </li>
  )
}

/**
 * What is on its way to the node: a small list in a corner that never blocks the desk. Nothing is drawn while nothing is kept. A failure
 * stays with its reason until the owner sends it again (the same signed decision) or discards it; a decision leaves only when the node
 * has taken it.
 */
export function SendingTray() {
  const { t } = useI18n()
  // A decision on a request is told in the inbox, among the recent decisions, and not here: this is for what has no request to leave (a ticket's priority, a message).
  // A new ticket is told only when it cannot go: its way is not told while it is on it, and the list of tasks shows it from the moment it is asked for.
  // A message is told here only when its sending stopped: while it is on its way the conversation shows it as written and says nothing.
  const entries = useOutbox().entries.filter((entry) => entry.kind !== 'answer' && !(entry.kind === 'ticket' && entry.phase === 'sending') && !(entry.kind === 'message' && entry.phase !== 'failed'))
  if (entries.length === 0) return null
  const hasMessages = entries.some((entry) => entry.kind === 'message')
  const hasDecisions = entries.some((entry) => entry.kind !== 'message')
  const title = hasMessages && hasDecisions ? t.desk.tray.titleBoth : hasMessages ? t.desk.tray.titleMessages : t.desk.tray.title
  return (
    <section className="tray" role="region" aria-label={title} aria-live="polite">
      <h2 className="tray-head">
        {title} <span className="muted">({entries.length})</span>
      </h2>
      <ul>
        {entries.slice(0, LISTED).map((entry) => (
          <Entry key={entry.id} entry={entry} />
        ))}
      </ul>
      {entries.length > LISTED ? <p className="muted tray-more">{t.desk.tray.more(entries.length - LISTED)}</p> : null}
    </section>
  )
}
