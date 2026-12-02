import { useI18n } from '../i18n'
import { printable } from '../shared/printable'
import type { OutboxEntry } from './entry'
import { behaviorOf } from './kinds'
import { nextTryIn } from './nextTry'
import { useOutbox } from './OutboxProvider'
import './tray.css'

/** How many decisions are listed before the rest are counted. */
const LISTED = 4

/** How much of a message the tray shows of what is being sent. */
const SNIPPET_CHARACTERS = 80

const snippetOf = (text: string): string => {
  const one = printable(text.replace(/\s+/g, ' ').trim())
  return [...one].length <= SNIPPET_CHARACTERS ? one : `${[...one].slice(0, SNIPPET_CHARACTERS).join('')}…`
}

function Entry({ entry }: { entry: OutboxEntry }) {
  const { t, fmt } = useI18n()
  const text = t.desk.tray
  const outbox = useOutbox()
  const retry = nextTryIn(entry, t, fmt.relative)
  const title = printable(entry.itemTitle)
  // A refusal that the page has words for is told in them; any other is shown as the node or the browser said it.
  const refusal = behaviorOf(entry).refusalOf(entry.status, entry.reason)
  const words: Readonly<Record<string, string>> = entry.kind === 'ticket' ? text.ticketRefusals : text.priorityRefusals
  const refusalWords = refusal === undefined ? undefined : words[refusal]
  const failedReason = refusalWords ?? printable(entry.reason ?? '' /* stand-in-ok(optional): a failed send carries the reason the node or the browser gave; without one the line says only that it was not sent */)
  // A decision the node refused would be refused again as it is: the row says the node refused it, with its reason, and offers only to discard it. A message keeps its words and its send again.
  const isRefusedDecision = entry.kind !== 'message' && entry.phase === 'failed'
  return (
    <li className={`tray-entry is-${entry.phase}`}>
      <span className="tray-title">{title}</span>
      {entry.kind === 'message' ? <span className="tray-chose">{snippetOf(entry.signed.body.text)}</span> : entry.chosenLabel === undefined ? null : <span className="tray-chose">{t.desk.recent.chose(entry.chosenLabel)}</span>}
      <span className="tray-state">{entry.phase === 'sending' ? text.sending : entry.phase === 'retrying' ? text.retrying(retry) : isRefusedDecision ? t.desk.inbox.decided.refusedLead : text.failed(failedReason)}</span>
      {entry.phase === 'retrying' && entry.reason !== undefined ? <span className="tray-reason muted">{printable(entry.reason)}</span> : null}
      {isRefusedDecision && failedReason !== '' ? <span className="tray-reason muted">{failedReason}</span> : null}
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
  const entries = useOutbox().entries.filter((entry) => entry.kind !== 'answer' && !(entry.kind === 'ticket' && entry.phase === 'sending'))
  if (entries.length === 0) return null
  const failed = entries.filter((entry) => entry.phase === 'failed')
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
      {/* A new task has no request to give back: discarding it only drops it, so the note of the pile is not said for it. */}
      {failed.some((entry) => entry.kind !== 'message' && entry.kind !== 'ticket') ? <p className="muted tray-note">{t.desk.tray.discardNote}</p> : null}
      {failed.some((entry) => entry.kind === 'message') ? <p className="muted tray-note">{t.desk.tray.discardMessageNote}</p> : null}
    </section>
  )
}
