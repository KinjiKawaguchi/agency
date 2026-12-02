import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { lazy, Suspense } from 'react'
import { useApi } from '../api/context'
import { ApiError } from '../api/errors'
import { failureText } from '../api/failure'
import type { ConversationAnswer, ShownItem } from '../api/conversationAnswers'
import { conversationQuery } from '../api/queries'
import { useI18n } from '../i18n'
import type { Messages } from '../i18n/en'
import { Face } from '../people/Face'
import { printable } from '../shared/printable'
import { Loading, Skeleton } from '../shared/Skeleton'
import { isMessageIn, type KeptMessage } from '../outbox/entry'
import { useOutbox } from '../outbox/OutboxProvider'
import { Composer } from './Composer'
import { presenceOf } from './presence'
import { readInterval } from './readInterval'
import { useTalkAccess } from './useTalkAccess'
import './talk.css'
import '../i18n/areas/talk'

/** The Markdown renderer is large and only needed once a reply is shown. */
const Markdown = lazy(() => import('../markdown/Markdown').then((module) => ({ default: module.Markdown })))

/** After this long a delivered message with no reply says so, in words and never as a failure. */
const NO_REPLY_AFTER_MS = 24 * 60 * 60 * 1000

interface PageProps {
  org: string
  team: string
  talkWith: string
}

/** One conversation with an agent, to read: the owner's messages and where each stands, and the agent's replies, oldest first. */
export function ConversationPage({ org, team, talkWith }: PageProps) {
  const { t } = useI18n()
  const access = useTalkAccess()
  if (access.status === 'loading') return <Loading><Skeleton kind="short" /></Loading>
  if (access.status === 'unknown') return <p className="empty" role="alert">{failureText(t, access.error)}</p>
  if (access.status === 'none') return <p className="empty">{t.talk.unavailable}</p>
  return <Conversation org={org} team={team} talkWith={talkWith} />
}

function Conversation({ org, team, talkWith }: PageProps) {
  const { t } = useI18n()
  const api = useApi()
  const read = useQuery({ ...conversationQuery(api, org, team, talkWith), refetchInterval: (query) => readInterval(query.state.data?.isAwaitingReply) })
  if (read.data === undefined) {
    return (
      <>
        <Link className="talk-back" to="/talk">{t.talk.back}</Link>
        {read.error === null ? <Loading><Skeleton kind="title" /><Skeleton /></Loading> : <p className="empty" role="alert">{readFailure(t, read.error)}</p>}
      </>
    )
  }
  const conversation = read.data
  return <ConversationOf conversation={conversation} isStale={read.error !== null} org={org} team={team} talkWith={talkWith} />
}

/** A conversation the node says it has none of (404) is a missing conversation, whatever else is wrong with a read is the node being out of reach. */
const readFailure = (t: Messages, error: Error): string => (error instanceof ApiError && error.status === 404 ? t.talk.notFound : failureText(t, error))

/** The conversation as it was read, with the messages kept on this device that the node has not taken yet after it, and the composer. */
function ConversationOf({ conversation, isStale, org, team, talkWith }: PageProps & { conversation: ConversationAnswer; isStale: boolean }) {
  const { t } = useI18n()
  const known = new Set(conversation.entries.map((entry) => entry.id))
  // A kept message the node has already taken is in the conversation, which is where it is shown from then on.
  const kept = useOutbox().entries.filter((entry): entry is KeptMessage => isMessageIn(entry, org, team, talkWith) && !known.has(entry.id))
  return (
    <>
      <Link className="talk-back" to="/talk">{t.talk.back}</Link>
      <Header conversation={conversation} />
      {conversation.state === 'away' ? <p className="muted talk-away">{t.talk.away}</p> : null}
      {isStale ? <p className="muted talk-stale" role="status">{t.talk.readFailed}</p> : null}
      {conversation.readAt === undefined ? (
        // Not read from the team's node yet: it is being read, which is not "no messages".
        <Loading><p className="muted">{t.talk.reading}</p><Skeleton /></Loading>
      ) : conversation.entries.length === 0 && kept.length === 0 ? (
        <p className="muted">{t.talk.nothingWritten}</p>
      ) : (
        <ol className="talk-thread" aria-label={t.talk.conversationWith(conversation.label)}>
          {conversation.entries.map((entry) => (
            <Entry key={entry.id} entry={entry} conversation={conversation} />
          ))}
          {kept.map((entry) => (
            <KeptEntry key={entry.id} entry={entry} />
          ))}
        </ol>
      )}
      <Composer org={org} team={team} talkWith={talkWith} label={conversation.label} />
    </>
  )
}

/** A message of the owner's that the node has not taken yet: kept on this device, and sent as often as it takes (the tray has Send again and Discard). */
function KeptEntry({ entry }: { entry: KeptMessage }) {
  const { t, fmt } = useI18n()
  const untilRetry = entry.nextAt === undefined ? 0 : Date.parse(entry.nextAt) - Date.now()
  const retry = entry.nextAt === undefined || untilRetry <= 0 ? null : fmt.relative(entry.nextAt, t.time.justNow)
  const state = entry.phase === 'sending' ? t.talk.keptState.sending : entry.phase === 'retrying' ? t.talk.keptState.retrying(retry) : t.talk.keptState.failed(printable(entry.reason ?? '') /* stand-in-ok(optional): a failed send carries the reason the node or the browser gave; without one the line says only that it was not sent */)
  return (
    <li className={`talk-item is-mine is-kept is-${entry.phase}`}>
      <span className="talk-who">{t.talk.youWrote}</span>
      <p className="talk-text">{entry.signed.body.text}</p>
      <span className="talk-meta">
        <time className="muted talk-time" dateTime={entry.createdAt}>{fmt.dateTime(entry.createdAt)}</time>
        <span className="talk-status">{state}</span>
      </span>
    </li>
  )
}

function Header({ conversation }: { conversation: ConversationAnswer }) {
  const { t } = useI18n()
  const presence = presenceOf(conversation.state)
  return (
    <header className="talk-head">
      <Face label={conversation.label} kind="agent" size="lg" {...(presence === undefined ? {} : { state: presence })} />
      <h1 className="page-title">{t.talk.conversationWith(conversation.label)}</h1>
      <span className="muted">{t.talk.team(conversation.teamLabel)}</span>
      {conversation.state === 'working' || conversation.state === 'idle' || conversation.state === 'away' ? <span className="talk-state">{t.talk.states[conversation.state]}</span> : null}
    </header>
  )
}

function Entry({ entry, conversation }: { entry: ShownItem; conversation: ConversationAnswer }) {
  const { t, fmt } = useI18n()
  const when = <time className="muted talk-time" dateTime={entry.at}>{fmt.dateTime(entry.at)}</time>
  if (entry.kind === 'message') {
    return (
      <li className="talk-item is-mine">
        <span className="talk-who">{t.talk.youWrote}</span>
        <p className="talk-text">{entry.text}</p>
        <span className="talk-meta">
          {when}
          <span className={`talk-status is-${entry.state}`}>{stateLine(t, entry, conversation)}</span>
        </span>
      </li>
    )
  }
  if (entry.kind === 'held') {
    // A reply held back is drawn by the page, never by the agent's words: a frame and an icon that a reply's text cannot make, whatever it says.
    return (
      <li className="talk-item is-agent is-held">
        <HeldIcon />
        <div className="talk-body">
          <span className="talk-who">{t.talk.replyFrom(conversation.label)}</span>
          <p className="talk-held">{t.talk.held}</p>
          <span className="talk-meta">{when}</span>
        </div>
      </li>
    )
  }
  return (
    <li className="talk-item is-agent">
      <Face label={conversation.label} kind="agent" size="sm" />
      <div className="talk-body">
        <span className="talk-who">{t.talk.replyFrom(conversation.label)}</span>
        <div className="talk-text talk-reply">
          <Suspense fallback={<p className="muted">{t.app.loading}</p>}>
            <Markdown source={entry.text} />
          </Suspense>
        </div>
        <span className="talk-meta">{when}</span>
      </div>
    </li>
  )
}

/** The mark of a held reply: a lock, drawn by the page. */
function HeldIcon() {
  return (
    <svg className="talk-held-icon" data-icon="held" width="20" height="20" viewBox="0 0 20 20" aria-hidden="true" focusable="false">
      <rect x="4" y="9" width="12" height="8" rx="2" fill="currentColor" />
      <path d="M7 9V6.5a3 3 0 0 1 6 0V9" fill="none" stroke="currentColor" strokeWidth="2" />
    </svg>
  )
}

/** Where a message of the owner's stands, in the glossary's words: the node's state, and "no reply yet" for a delivered one that has waited a day. */
function stateLine(t: Messages, message: Extract<ShownItem, { kind: 'message' }>, conversation: ConversationAnswer): string {
  const words = t.talk.message
  if (message.state === 'queued') return words.queued(conversation.label)
  if (message.state === 'expired') return words.expired
  if (message.state === 'refused') return message.reason === undefined ? words.refusedNoReason : words.refused(message.reason)
  if (message.state === 'unknown') return words.unknown
  const isAnswered = conversation.entries.some((entry) => entry.kind !== 'message' && entry.inReplyTo.includes(message.id))
  const hasWaitedADay = Date.now() - Date.parse(message.at) > NO_REPLY_AFTER_MS
  return isAnswered || !hasWaitedADay ? words.delivered(conversation.label) : `${words.delivered(conversation.label)}. ${t.talk.noReplyYet}`
}
