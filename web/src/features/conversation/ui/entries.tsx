import { lazy, Suspense, useEffect, useRef } from 'react'
import type { ConversationAnswer, ShownItem } from '@/api/conversationAnswers'
import { useI18n } from '@/i18n'
import type { Messages } from '@/i18n/en'
import { Face } from '@/people/Face'
import { writeTail } from '@/api/writeFailure'
import { MESSAGE_ANCHOR, type KeptMessage } from '@/outbox/entry'
import { useOutbox } from '@/outbox/OutboxProvider'
import { refusalOf } from '../model/refusalOf'
import { RefusalLine } from './refusal/RefusalLine'
import { writeAgain } from '../model/writeAgain'
import './conversation.css'
import '@/i18n/areas/talk'

/** The Markdown renderer is large and only needed once a reply is shown. */
const Markdown = lazy(() => import('@/markdown/Markdown').then((module) => ({ default: module.Markdown })))

/** After this long a delivered message with no reply says so, in words and never as a failure. */
const NO_REPLY_AFTER_MS = 24 * 60 * 60 * 1000

/** The head of an entry: who wrote it and when. */
function Head({ who, at, note }: { who: string; at: string; note?: string }) {
  const { fmt } = useI18n()
  return (
    <div className="talk-h">
      <span className="talk-who">{who}</span>
      <time className="muted talk-time" dateTime={at}>{fmt.dateTime(at)}</time>
      {note === undefined ? null : <span className="muted talk-note">{note}</span>}
    </div>
  )
}

/** An entry of the conversation as the node holds it: the owner's message, the agent's reply, or a reply held back. */
export function Entry({ entry, conversation }: { entry: ShownItem; conversation: ConversationAnswer }) {
  const { t } = useI18n()
  if (entry.kind === 'message') {
    const status = entry.state === 'expired' || entry.state === 'refused' ? undefined : stateLine(t, entry, conversation)
    return (
      <li className="talk-item is-mine">
        <Face label={t.talk.youWrote} kind="human" size="sm" />
        <div className="talk-body">
          <Head who={t.talk.youWrote} at={entry.at} />
          <p className="talk-text">{entry.text}</p>
          {status === undefined ? null : <p className={`talk-status is-${entry.state}`}>{status}</p>}
          {entry.state === 'expired' || entry.state === 'refused' ? (
            // The line stays as the record of what happened; an expired message's words go back into the box as a new message.
            <RefusalLine
              state={entry.state}
              refusal={entry.state === 'expired' ? { kind: 'expired' } : refusalOf(entry.reason)}
              onWriteAgain={() => writeAgain({ org: conversation.org, team: conversation.team, talkWith: conversation.talkWith, text: entry.text })}
            />
          ) : null}
        </div>
      </li>
    )
  }
  if (entry.kind === 'held') {
    // A reply held back is drawn by the page, never by the agent's words: a frame and an icon that a reply's text cannot make, whatever it says.
    return (
      <li className="talk-item is-agent is-held">
        <Face label={conversation.label} kind="agent" size="sm" />
        <div className="talk-body">
          <Head who={t.talk.replyFrom(conversation.label)} at={entry.at} />
          <p className="talk-rule talk-held">
            <HeldIcon />
            {t.talk.held}
          </p>
        </div>
      </li>
    )
  }
  return (
    <li className="talk-item is-agent">
      <Face label={conversation.label} kind="agent" size="sm" />
      <div className="talk-body">
        <Head who={t.talk.replyFrom(conversation.label)} at={entry.at} {...(entry.isWrittenAgain === true ? { note: t.talk.writtenAgain } : {})} />
        <div className="talk-text talk-reply">
          <Suspense fallback={<p className="muted">{t.app.loading}</p>}>
            <Markdown source={entry.text} />
          </Suspense>
        </div>
      </div>
    </li>
  )
}

/**
 * A message of the owner's that the node's copy has not replaced yet: kept on this device and sent as often as it takes, or taken by the node and waiting for the
 * conversation to hold it. It shows as written, in its place at the end, and says it is being sent until the node's copy takes its place; when the sending stopped it
 * says so instead, with the way to send it again or to discard it.
 */
export function KeptEntry({ entry }: { entry: KeptMessage }) {
  const { t } = useI18n()
  const outbox = useOutbox()
  const isStopped = entry.phase === 'failed'
  const row = useRef<HTMLLIElement>(null)
  // A link to a message that did not go opens its conversation at it.
  useEffect(() => {
    if (window.location.hash === `#${MESSAGE_ANCHOR}${entry.id}`) row.current?.scrollIntoView?.({ block: 'nearest' })
  }, [entry.id])
  return (
    <li ref={row} id={`${MESSAGE_ANCHOR}${entry.id}`} className={`talk-item is-mine is-kept is-${entry.phase}`}>
      <Face label={t.talk.youWrote} kind="human" size="sm" />
      <div className="talk-body">
        <Head who={t.talk.youWrote} at={entry.createdAt} />
        <p className="talk-text">{entry.signed.body.text}</p>
        {isStopped ? (
          <>
            <p className="talk-status is-failed">{entry.isUnreachable === true ? t.desk.tray.unreachable : t.app.writeFailure(t.talk.keptState.failed, writeTail(t, entry.status, entry.reason, entry.code))}</p>
            <p className="talk-actions">
              <button className="btn small" type="button" onClick={() => outbox.sendAgain(entry.id)}>
                {t.desk.tray.sendAgain}
              </button>
              <button className="btn small" type="button" onClick={() => outbox.discard(entry.id)}>
                {t.desk.tray.discard}
              </button>
            </p>
          </>
        ) : (
          <p className="talk-status is-sending">{t.talk.keptState.sending}</p>
        )}
      </div>
    </li>
  )
}

/** The mark of a held reply: a lock, drawn by the page. */
function HeldIcon() {
  return (
    <svg className="talk-held-icon" data-icon="held" width="16" height="16" viewBox="0 0 20 20" aria-hidden="true" focusable="false">
      <rect x="4" y="9" width="12" height="8" rx="2" fill="currentColor" />
      <path d="M7 9V6.5a3 3 0 0 1 6 0V9" fill="none" stroke="currentColor" strokeWidth="2" />
    </svg>
  )
}

/**
 * What the line under a message of the owner's says, in the glossary's words: nothing for a delivered one (it shows as written, as every message does at once),
 * "no reply yet" for a delivered one that has waited a day, and where it is for one that waits. A message that did not arrive has its own line (`RefusalLine`).
 */
function stateLine(t: Messages, message: Extract<ShownItem, { kind: 'message' }>, conversation: ConversationAnswer): string | undefined {
  const words = t.talk.message
  if (message.state === 'queued') return conversation.state === 'away' ? words.queuedAway(conversation.label) : words.queued(conversation.label)
  if (message.state === 'unknown') return words.unknown
  const isAnswered = conversation.entries.some((entry) => entry.kind !== 'message' && entry.inReplyTo.includes(message.id))
  const hasWaitedADay = Date.now() - Date.parse(message.at) > NO_REPLY_AFTER_MS
  return isAnswered || !hasWaitedADay ? undefined : t.talk.noReplyYet
}
