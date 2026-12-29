import { useQueryClient } from '@tanstack/react-query'
import { useEffect, useRef, useState } from 'react'
import { useApi } from '@/api/context'
import type { ConversationAnswer } from '@/api/conversationAnswers'
import { conversationQuery } from '@/api/queries'
import { errorOf } from '@/reading/reading'
import { useRead } from '@/reading/useRead'
import { isMessageIn, type KeptMessage } from '@/outbox/entry'
import { useOutbox, type Outbox } from '@/outbox/OutboxProvider'
import { ConversationHead } from './ConversationHead'
import { Dock } from './Dock'
import { LaterState } from './states/LaterState'
import { Thread } from './Thread'
import { presenceOf } from '../model/presence'
import { readInterval } from '../model/readInterval'
import { useFollowEnd } from '../model/useFollowEnd'
import { useOnScreen } from '../model/useOnScreen'
import { useReadMark } from '../model/useReadMark'
import { useTalkCapabilities } from '@/entities/conversation'
import '@/shared/ui/theme.css'
import './conversation.css'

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
  const api = useApi()
  const { org, team, talkWith } = props
  const queryClient = useQueryClient()
  const options = conversationQuery(api, org, team, talkWith)
  const read = useRead({ ...options, refetchInterval: (query) => readInterval(query.state.data?.isAwaitingReply) })
  const readAgain = (): void => void queryClient.refetchQueries({ queryKey: options.queryKey })
  if (read.status !== 'complete') {
    const error = read.status === 'unreadable' ? errorOf(read.failures) : undefined
    return <LaterState>{({ Unread }) => <Unread {...props} isInWindow={isInWindow} error={error} onAgain={readAgain} />}</LaterState>
  }
  // What was read stays on the screen when a later read fails, and says so.
  return <ConversationOf conversation={read.value} onStale={read.refreshFailed === undefined ? undefined : readAgain} isInWindow={isInWindow} {...props} />
}

/** The messages of this conversation that the owner wrote and the conversation does not hold yet, in the order they were written: the ones the node has not taken, and the ones it has taken whose copy is not read. */
function messagesAwaitingTheirCopy(outbox: Outbox, org: string, team: string, talkWith: string): KeptMessage[] {
  const entries = [...outbox.entries, ...outbox.takenMessages].filter((entry): entry is KeptMessage => isMessageIn(entry, org, team, talkWith))
  return entries.sort((first, second) => Date.parse(first.createdAt) - Date.parse(second.createdAt))
}

/**
 * The conversation as it was read, in the order of a chat: the oldest entry on top and the newest at the bottom, with the messages kept on this device that
 * the node has not taken yet after it, and the box to write fixed at the foot of the page. Opening it, a message sent and a reply that comes go to the bottom.
 */
function ConversationOf({ conversation, onStale, org, team, talkWith, isInWindow, way }: PageProps & { conversation: ConversationAnswer; /** Given once a later read has failed: asks again. */ onStale: (() => void) | undefined; isInWindow: boolean }) {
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
  // The first time the thread is drawn, a message sent, and a reply that arrives while the owner is at the end take the owner there.
  const own = kept.length + conversation.entries.filter((entry) => entry.kind === 'message').length
  const { isAway: isAbove, hasNew, toNewest } = useFollowEnd(chat, { total, own, isReady: conversation.readAt !== undefined })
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
        <LaterState>{({ ReadingShape }) => <ReadingShape />}</LaterState>
      ) : total === 0 ? (
        <LaterState>{({ Nothing }) => <Nothing name={conversation.label} state={presenceOf(conversation.state)} />}</LaterState>
      ) : (
        <Thread conversation={conversation} kept={kept} isAllShown={isAllShown} onShowAll={() => setIsAllShown(true)} onEnd={setEnd} />
      )}
      <Dock org={org} team={team} talkWith={talkWith} label={conversation.label} isAway={conversation.state === 'away'} onStale={onStale} toNewest={{ isOffered: isAbove, hasNew, go: toNewest }} />
    </div>
  )
}
