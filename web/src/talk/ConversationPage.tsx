import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { useRef, useState } from 'react'
import { useApi } from '../api/context'
import { ApiError } from '../api/errors'
import { failureText } from '../api/failure'
import type { ConversationAnswer } from '../api/conversationAnswers'
import { conversationQuery } from '../api/queries'
import { useI18n } from '../i18n'
import type { Messages } from '../i18n/en'
import { Face } from '../people/Face'
import { Loading, Skeleton } from '../shared/Skeleton'
import { isMessageIn, type KeptMessage } from '../outbox/entry'
import { useOutbox } from '../outbox/OutboxProvider'
import { Composer } from './Composer'
import { CustodyNotice } from './CustodyNotice'
import { Entry, KeptEntry } from './entries'
import { presenceOf } from './presence'
import { readInterval } from './readInterval'
import { useOnScreen } from './useOnScreen'
import { useReadMark } from './useReadMark'
import { useScrollToEnd } from './useScrollToEnd'
import { useTalkCapabilities } from './useTalkCapabilities'
import { useTalkAccess } from './useTalkAccess'
import './talk.css'
import '../i18n/areas/talk'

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

/** How many of the newest entries show before the owner asks for the earlier ones. */
const SHOWN_AT_FIRST = 8

/**
 * The conversation as it was read, in the order of a chat: the oldest entry on top and the newest at the bottom, with the messages kept on this device that
 * the node has not taken yet after it, and the box to write fixed at the foot of the page. Opening it, a message sent and a reply that comes go to the bottom.
 */
function ConversationOf({ conversation, isStale, org, team, talkWith }: PageProps & { conversation: ConversationAnswer; isStale: boolean }) {
  const { t } = useI18n()
  const known = new Set(conversation.entries.map((entry) => entry.id))
  // A kept message the node has already taken is in the conversation, which is where it is shown from then on.
  const kept = useOutbox().entries.filter((entry): entry is KeptMessage => isMessageIn(entry, org, team, talkWith) && !known.has(entry.id))
  const [isAllShown, setIsAllShown] = useState(false)
  const thread = useRef<HTMLOListElement>(null)
  const total = conversation.entries.length + kept.length
  const hidden = isAllShown ? 0 : Math.max(0, total - SHOWN_AT_FIRST)
  const shownKept = kept.slice(Math.max(0, kept.length - (total - hidden)))
  const shownEntries = conversation.entries.slice(Math.max(0, conversation.entries.length - (total - hidden - shownKept.length)))
  const chat = useRef<HTMLDivElement>(null)
  // What comes at the bottom takes the owner there: the first time the thread is drawn, a message sent, a reply that arrives.
  useScrollToEnd(total, conversation.readAt !== undefined, chat)
  // The newest entry of the conversation that the node holds, once it has been on the screen, is what the owner has read: the node counts the replies after it, and keeps the mark for every client.
  const [end, setEnd] = useState<HTMLLIElement | null>(null)
  const { canCountUnread } = useTalkCapabilities()
  useReadMark({ place: { org, team, talkWith }, newest: conversation.entries.at(-1)?.id, isOnScreen: useOnScreen(end), isOffered: canCountUnread })
  return (
    <div className="talk-chat" ref={chat}>
      <Link className="talk-back" to="/talk">{t.talk.back}</Link>
      <Header conversation={conversation} org={org} team={team} />
      {conversation.state === 'away' ? (
        <p className="talk-rule is-warn talk-away">
          <strong>{t.talk.awayTitle(conversation.label)}</strong>
          <span>{t.talk.away}</span>
        </p>
      ) : null}
      {isStale ? <p className="talk-rule talk-stale" role="status">{t.talk.readFailed}</p> : null}
      <CustodyNotice org={org} team={team} talkWith={talkWith} />
      {conversation.readAt === undefined ? (
        // Not read from the team's node yet: it is being read, which is not "no messages".
        <Loading><p className="muted">{t.talk.reading}</p><Skeleton /></Loading>
      ) : total === 0 ? (
        <p className="muted talk-empty">{t.talk.nothingWritten}</p>
      ) : (
        <>
          {hidden === 0 ? null : (
            <div className="talk-fold">
              <button type="button" className="btn" onClick={() => setIsAllShown(true)}>{t.talk.earlier(String(hidden))}</button>
              <button
                type="button"
                className="btn quiet"
                onClick={() => {
                  setIsAllShown(true)
                  // Once the whole thread is drawn, its first entry is at the top of it.
                  requestAnimationFrame(() => thread.current?.scrollIntoView?.({ block: 'start' }))
                }}
              >
                {t.talk.toFirst}
              </button>
            </div>
          )}
          <ol ref={thread} className="talk-thread" aria-label={t.talk.conversationWith(conversation.label)}>
            {shownEntries.map((entry) => (
              <Entry key={entry.id} entry={entry} conversation={conversation} />
            ))}
            {shownKept.map((entry) => (
              <KeptEntry key={entry.id} entry={entry} />
            ))}
            {/* The end of the thread, which takes no room: what the read mark waits to see on the screen. */}
            <li ref={setEnd} className="talk-end" aria-hidden="true" />
          </ol>
        </>
      )}
      <div className="talk-dock">
        {conversation.isAwaitingReply ? (
          <p className="talk-waiting" role="status">
            <i aria-hidden="true" />
            {t.talk.waitingFor(conversation.label)}
          </p>
        ) : null}
        <Composer org={org} team={team} talkWith={talkWith} label={conversation.label} />
      </div>
    </div>
  )
}

function Header({ conversation, org, team }: { conversation: ConversationAnswer; org: string; team: string }) {
  const { t } = useI18n()
  const presence = presenceOf(conversation.state)
  return (
    <header className="talk-head">
      <Face label={conversation.label} kind="agent" size="lg" {...(presence === undefined ? {} : { state: presence })} />
      <div className="talk-head-text">
        <h1 className="page-title">{conversation.label}</h1>
        <span className="muted talk-facts">
          {conversation.state === 'working' || conversation.state === 'idle' || conversation.state === 'away' ? <span className="talk-state">{t.talk.states[conversation.state]}</span> : null}
          <span>{t.talk.team(conversation.teamLabel)}</span>
        </span>
      </div>
      <Link className="btn quiet" to="/org/{-$org}/{-$unit}" params={{ org, unit: team }}>{t.talk.seeInOrg}</Link>
    </header>
  )
}
