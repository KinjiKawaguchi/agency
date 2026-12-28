import { useEffect, useRef, useState } from 'react'
import { useApi } from '@/api/context'
import { ApiError } from '@/api/errors'
import { failureText } from '@/api/failure'
import type { ConversationAnswer } from '@/api/conversationAnswers'
import { conversationQuery } from '@/api/queries'
import { useI18n } from '@/i18n'
import type { Messages } from '@/i18n/en'
import { errorOf } from '@/reading/reading'
import { useRead } from '@/reading/useRead'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { isMessageIn, type KeptMessage } from '@/outbox/entry'
import { useOutbox, type Outbox } from '@/outbox/OutboxProvider'
import { Composer } from './Composer'
import { CustodyNotice } from './CustodyNotice'
import { ConversationHead } from './ConversationHead'
import { DockNotice } from './DockNotice'
import { Thread } from './Thread'
import { readInterval } from '../model/readInterval'
import { useOnScreen } from '../model/useOnScreen'
import { useReadMark } from '../model/useReadMark'
import { useScrollToEnd } from '../model/useScrollToEnd'
import { useTalkCapabilities } from '@/entities/conversation'
import '@/shared/ui/theme.css'
import './conversation.css'
import './dock.css'
import '@/i18n/areas/talk'

interface PageProps {
  org: string
  team: string
  talkWith: string
  /** Drawn in the talk window, which has its own head (the name, the team and the buttons) and its own scrolling: the conversation then draws no head of its own. */
  isInWindow?: boolean
  /** Where the agent's team is in the org, for the head; none where the chart is not read. */
  way?: readonly string[] | undefined
}

/** One conversation with an agent, to read: the owner's messages and where each stands, and the agent's replies, oldest first. The pane that holds it has the way back and says nothing of the list. */
export function ConversationPage({ isInWindow = false, ...props }: PageProps) {
  const { t } = useI18n()
  const api = useApi()
  const { org, team, talkWith } = props
  const read = useRead({ ...conversationQuery(api, org, team, talkWith), refetchInterval: (query) => readInterval(query.state.data?.isAwaitingReply) })
  if (read.status === 'unreadable') return <p className="empty" role="alert">{readFailure(t, errorOf(read.failures))}</p>
  if (read.status !== 'complete') return <Loading><Skeleton kind="title" /><Skeleton /></Loading>
  // What was read stays on the screen when a later read fails, and says so.
  return <ConversationOf conversation={read.value} isStale={read.refreshFailed !== undefined} isInWindow={isInWindow} {...props} />
}

/** A conversation the node says it has none of (404) is a missing conversation, whatever else is wrong with a read is the node being out of reach. */
const readFailure = (t: Messages, error: Error): string => (error instanceof ApiError && error.status === 404 ? t.talk.notFound : failureText(t, error))

/** The messages of this conversation that the owner wrote and the conversation does not hold yet, in the order they were written: the ones the node has not taken, and the ones it has taken whose copy is not read. */
function messagesAwaitingTheirCopy(outbox: Outbox, org: string, team: string, talkWith: string): KeptMessage[] {
  const entries = [...outbox.entries, ...outbox.takenMessages].filter((entry): entry is KeptMessage => isMessageIn(entry, org, team, talkWith))
  return entries.sort((first, second) => Date.parse(first.createdAt) - Date.parse(second.createdAt))
}

/**
 * The conversation as it was read, in the order of a chat: the oldest entry on top and the newest at the bottom, with the messages kept on this device that
 * the node has not taken yet after it, and the box to write fixed at the foot of the page. Opening it, a message sent and a reply that comes go to the bottom.
 */
function ConversationOf({ conversation, isStale, org, team, talkWith, isInWindow, way }: PageProps & { conversation: ConversationAnswer; isStale: boolean; isInWindow: boolean }) {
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
  const total = conversation.entries.length + kept.length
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
      {isInWindow ? null : <ConversationHead conversation={conversation} org={org} team={team} way={way} />}
      {conversation.readAt === undefined ? (
        // Not read from the team's node yet: it is being read, which is not "no messages".
        <Loading><p className="muted">{t.talk.reading}</p><Skeleton /></Loading>
      ) : total === 0 ? (
        <p className="muted talk-empty">{t.talk.nothingWritten}</p>
      ) : (
        <Thread conversation={conversation} kept={kept} isAllShown={isAllShown} onShowAll={() => setIsAllShown(true)} onEnd={setEnd} />
      )}
      <div className="talk-dock">
        {conversation.isAwaitingReply ? <Waiting label={conversation.label} /> : null}
        {isStale ? <DockNotice what={t.talk.readFailedLead} why={t.talk.readFailed} isTrouble role="status" className="talk-stale" /> : null}
        {conversation.state === 'away' ? <DockNotice what={t.talk.awayTitle(conversation.label)} why={t.talk.away} className="talk-away" /> : null}
        <CustodyNotice org={org} team={team} talkWith={talkWith} />
        <Composer org={org} team={team} talkWith={talkWith} label={conversation.label} />
      </div>
    </div>
  )
}

/** That the agent is at it: three dots that move, and the words. */
function Waiting({ label }: { label: string }) {
  const { t } = useI18n()
  return (
    <p className="talk-waiting" role="status">
      <span className="talk-dots" aria-hidden="true">
        <i />
        <i />
        <i />
      </span>
      {t.talk.waitingFor(label)}
    </p>
  )
}
