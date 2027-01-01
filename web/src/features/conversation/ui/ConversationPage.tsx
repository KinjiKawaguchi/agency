import { useQueryClient } from '@tanstack/react-query'
import { useEffect, useRef, useState, type RefObject } from 'react'
import { ApiError } from '@/api/errors'
import { useApi } from '@/api/context'
import type { ConversationAnswer } from '@/api/conversationAnswers'
import { conversationQuery } from '@/api/queries'
import { participantEntry, useTalkableAgents } from '@/entities/conversation'
import { whenIdle } from '@/shared/lib/loading'
import { partInfo } from '@/shared/partInfo'
import { errorOf, useReadDetail } from '@/shared/reading'
import { isMessageIn, useOutbox, type KeptMessage, type Outbox } from '@/entities/outbox'
import { ChatThread } from './ChatThread'
import { ConversationHead } from './ConversationHead'
import { SendingProvider } from './Sending'
import { Dock } from './Dock'
import { LaterState } from './states/LaterState'
import { presenceOf } from '../model/presence'
import { readInterval } from '../model/readInterval'
import { useFollowEnd } from '../model/useFollowEnd'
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
  // The first mark in a chat often comes because the network is gone, when the file that says why could not come any more.
  useEffect(() => whenIdle(() => void partInfo.load().catch(() => undefined)), [])
  const { org, team, talkWith } = props
  const queryClient = useQueryClient()
  const options = conversationQuery(api, org, team, talkWith)
  // The cache may still hold the unread line of a previous visit, or a notification's read. Ask on every open, even a quick return.
  const place = JSON.stringify(options.queryKey)
  const version = queryClient.getQueryState(options.queryKey)?.dataUpdateCount
  const [opened, setOpened] = useState({ place, version })
  if (opened.place !== place) setOpened({ place, version })
  const { reading: read, failure } = useReadDetail({
    ...options, staleTime: 0,
    // An identical answer can share both its data and timestamp with the cache. Observe completion even then.
    notifyOnChangeProps: 'all',
    refetchInterval: (query) => readInterval(query.state.data?.isAwaitingReply),
  })
  const readAgain = (): void => void queryClient.refetchQueries({ queryKey: options.queryKey })
  const chat = useRef<HTMLDivElement>(null)
  const listed = participantEntry(useTalkableAgents(), org, team, talkWith)
  const error = read.status === 'unreadable' ? errorOf(read.failures) : failure
  const waiting = <LaterState>{({ Unread }) => <Unread label={listed?.label} isInWindow={isInWindow} error={error} onAgain={readAgain} />}</LaterState>
  if (error instanceof ApiError && (error.status === 403 || error.status === 404)) return waiting
  // Keep the same button and its open card as the list's name gives way to the conversation's.
  const current = read.status === 'complete' && version !== opened.version ? read : undefined
  const agent = current === undefined ? listed : current.value
  return (
    <div className="talk-chat" ref={chat}>
      {isInWindow || agent === undefined ? null : <ConversationHead conversation={agent} member={listed?.orgAgent} org={org} team={team} way={props.way} />}
      {current === undefined ? waiting : (
        <ConversationOf chat={chat} conversation={current.value} onStale={current.refreshFailed === undefined ? undefined : readAgain} {...props} />
      )}
    </div>
  )
}

/** The messages of this conversation that the owner wrote and the conversation does not hold yet, in the order they were written: the ones the node has not taken, and the ones it has taken whose copy is not read. */
function messagesAwaitingTheirCopy(outbox: Outbox, org: string, team: string, talkWith: string): KeptMessage[] {
  const entries = [...outbox.entries, ...outbox.takenMessages].filter((entry): entry is KeptMessage => isMessageIn(entry, org, team, talkWith))
  return entries.sort((first, second) => Date.parse(first.createdAt) - Date.parse(second.createdAt))
}

/**
 * The conversation as it was read, in the order of a chat: the oldest entry on top and the newest at the bottom, with the messages kept on this device that
 * the node has not taken yet after it, and the box to write fixed at the foot of the page. Opening it starts at the first new reply, or the end.
 */
function ConversationOf({ conversation, onStale, org, team, talkWith, chat }: PageProps & { conversation: ConversationAnswer; /** Given once a later read has failed: asks again. */ onStale: (() => void) | undefined; chat: RefObject<HTMLDivElement | null> }) {
  const outbox = useOutbox()
  const known = new Set(conversation.entries.map((entry) => entry.id))
  // A message of the owner's stays where it was written from the moment it is sent: kept here while the node has not taken it, and after, until the conversation that was read holds it, which is where it is shown from then on.
  const kept = messagesAwaitingTheirCopy(outbox, org, team, talkWith).filter((entry) => !known.has(entry.id))
  const heldIds = outbox.takenMessages.filter((entry) => known.has(entry.id)).map((entry) => entry.id)
  useEffect(() => {
    if (heldIds.length > 0) outbox.settle(heldIds)
  }, [heldIds.join(','), outbox.settle])
  // The page is not drawn anew for another agent, so what belongs to one chat is kept by it. The box to write is not: a box drawn anew while a message is signed would keep the words sent.
  const place = `${org}/${team}/${talkWith}`
  const opening = useOpening(place, conversation)
  const total = conversation.entries.length + kept.length
  // A message sent, and a reply that arrives while the owner is at the end take the owner there.
  const own = kept.length + conversation.entries.filter((entry) => entry.kind === 'message').length
  const { isAway: isAbove, hasNew, toNewest, judge } = useFollowEnd(chat, { place, total, own, isAwaiting: conversation.isAwaitingReply, isReady: conversation.readAt !== undefined })
  return (
    <SendingProvider conversation={{ org, team, talkWith, label: conversation.label, teamLabel: conversation.teamLabel, isReading: conversation.readAt === undefined }}>
      {conversation.readAt === undefined ? (
        // Not read from the team's node yet: it is being read, which is not "no messages".
        <LaterState>{({ ReadingShape }) => <ReadingShape />}</LaterState>
      ) : total === 0 ? (
        <LaterState>{({ Nothing }) => <Nothing name={conversation.label} state={presenceOf(conversation.state)} />}</LaterState>
      ) : (
        <ChatThread key={place} place={{ org, team, talkWith }} conversation={conversation} opening={opening} kept={kept} onShownAll={judge} />
      )}
      <Dock org={org} team={team} talkWith={talkWith} label={conversation.label} isAway={conversation.state === 'away'} onStale={onStale} toNewest={{ isOffered: isAbove, hasNew, go: toNewest }} />
    </SendingProvider>
  )
}

/** Keep just the opening answer's boundary, including its absence. A mark or poll must not move it. */
function useOpening(place: string, { firstUnread, unread }: ConversationAnswer) {
  const opening = firstUnread !== undefined && unread !== undefined ? { id: firstUnread, count: unread } : undefined
  const [at, setAt] = useState({ place, opening })
  if (at.place !== place) setAt({ place, opening })
  return at.opening
}
