import { Link } from '@tanstack/react-router'
import { useEffect, useRef, useState } from 'react'
import { useApi } from '@/api/context'
import { ApiError } from '@/api/errors'
import { failureText } from '@/api/failure'
import type { ConversationAnswer } from '@/api/conversationAnswers'
import { conversationQuery } from '@/api/queries'
import { useI18n } from '@/i18n'
import type { Messages } from '@/i18n/en'
import { Face } from '@/people/Face'
import { errorOf } from '@/reading/reading'
import { useRead } from '@/reading/useRead'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { isMessageIn, type KeptMessage } from '@/outbox/entry'
import { useOutbox, type Outbox } from '@/outbox/OutboxProvider'
import { Composer } from './Composer'
import { CustodyNotice } from './CustodyNotice'
import { Entry, KeptEntry } from './entries'
import { presenceOf } from '../model/presence'
import { readInterval } from '../model/readInterval'
import { useOnScreen } from '../model/useOnScreen'
import { useReadMark } from '../model/useReadMark'
import { useScrollToEnd } from '../model/useScrollToEnd'
import { useTalkCapabilities } from '@/entities/conversation'
import './conversation.css'
import '@/i18n/areas/talk'

interface PageProps {
  org: string
  team: string
  talkWith: string
  /** Drawn in the talk window, which has its own head (the name, the team and the buttons) and its own scrolling: the conversation then draws no head of its own. */
  isInWindow?: boolean
}

/** One conversation with an agent, to read: the owner's messages and where each stands, and the agent's replies, oldest first. The pane that holds it has the way back and says nothing of the list. */
export function ConversationPage({ org, team, talkWith, isInWindow = false }: PageProps) {
  return <Conversation org={org} team={team} talkWith={talkWith} isInWindow={isInWindow} />
}

function Conversation({ org, team, talkWith, isInWindow }: PageProps) {
  const { t } = useI18n()
  const api = useApi()
  const read = useRead({ ...conversationQuery(api, org, team, talkWith), refetchInterval: (query) => readInterval(query.state.data?.isAwaitingReply) })
  if (read.status === 'unreadable') return <p className="empty" role="alert">{readFailure(t, errorOf(read.failures))}</p>
  if (read.status !== 'complete') return <Loading><Skeleton kind="title" /><Skeleton /></Loading>
  // What was read stays on the screen when a later read fails, and says so.
  return <ConversationOf conversation={read.value} isStale={read.refreshFailed !== undefined} org={org} team={team} talkWith={talkWith} isInWindow={isInWindow === true} />
}

/** A conversation the node says it has none of (404) is a missing conversation, whatever else is wrong with a read is the node being out of reach. */
const readFailure = (t: Messages, error: Error): string => (error instanceof ApiError && error.status === 404 ? t.talk.notFound : failureText(t, error))

/** How many of the newest entries show before the owner asks for the earlier ones. */
const SHOWN_AT_FIRST = 8

/** The messages of this conversation that the owner wrote and the conversation does not hold yet, in the order they were written: the ones the node has not taken, and the ones it has taken whose copy is not read. */
function messagesAwaitingTheirCopy(outbox: Outbox, org: string, team: string, talkWith: string): KeptMessage[] {
  const entries = [...outbox.entries, ...outbox.takenMessages].filter((entry): entry is KeptMessage => isMessageIn(entry, org, team, talkWith))
  return entries.sort((first, second) => Date.parse(first.createdAt) - Date.parse(second.createdAt))
}

/**
 * The conversation as it was read, in the order of a chat: the oldest entry on top and the newest at the bottom, with the messages kept on this device that
 * the node has not taken yet after it, and the box to write fixed at the foot of the page. Opening it, a message sent and a reply that comes go to the bottom.
 */
function ConversationOf({ conversation, isStale, org, team, talkWith, isInWindow }: PageProps & { conversation: ConversationAnswer; isStale: boolean; isInWindow: boolean }) {
  const { t } = useI18n()
  const outbox = useOutbox()
  const known = new Set(conversation.entries.map((entry) => entry.id))
  // A message of the owner's stays where it was written from the moment it is sent: kept here while the node has not taken it, and after, until the conversation that was read holds it, which is where it is shown from then on.
  const kept = messagesAwaitingTheirCopy(outbox, org, team, talkWith).filter((entry) => !known.has(entry.id))
  const heldIds = outbox.takenMessages.filter((entry) => known.has(entry.id)).map((entry) => entry.id)
  useEffect(() => {
    if (heldIds.length > 0) outbox.settle(heldIds)
  }, [heldIds.join(','), outbox.settle])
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
  const isEndOnScreen = useOnScreen(end)
  // Only the open conversation is marked, and only once its thread is drawn: entries the node holds while the team's node has not been read are shown as a skeleton, and a skeleton is not seen.
  useReadMark({ place: { org, team, talkWith }, newest: conversation.entries.at(-1)?.id, isOnScreen: isEndOnScreen && conversation.readAt !== undefined, isOffered: canCountUnread })
  return (
    <div className="talk-chat" ref={chat}>
      {isInWindow ? null : <Header conversation={conversation} org={org} team={team} />}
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
