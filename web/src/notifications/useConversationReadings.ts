// reading-exception(2027-01-31, #1733): read with the query's own result, not yet through the reading type
import { useQueries, useQuery, useQueryClient } from '@tanstack/react-query'
import { useEffect, useRef, useState } from 'react'
import type { ConversationAnswer, ConversationListAnswer } from '../api/conversationAnswers'
import { useApi } from '../api/context'
import { conversationQuery, conversationsQuery } from '../api/queries'
import { useTalkAccess } from '../talk/useTalkAccess'
import { conversationsEnded, conversationsToRead, type WantedConversation } from './readings'

/** How soon the conversations awaiting a reply are read again, and how often the list that says which they are. The Talk page reads its own the same way. */
const AWAITING_MS = 3_000
const CONVERSATIONS_MS = 15_000

/** A conversation that stopped awaiting a reply, and when: it is read until a read that began after that has answered. */
interface Ended {
  one: WantedConversation
  since: number
}

const isSame = (a: WantedConversation, b: WantedConversation): boolean => a.org === b.org && a.team === b.team && a.talkWith === b.talkWith

/**
 * The conversations with agents that are read for what is new, and what was read of each: those awaiting a reply, the one on screen, and each
 * that has just stopped awaiting one, once more (the node stops saying it awaits as soon as the reply is kept, which can be before the page has read
 * it). Only the owner's node that lists `agentMessages` is asked, as the Talk page is.
 */
export function useConversationReadings(isOn: boolean, onScreen: WantedConversation | undefined): { wanted: WantedConversation[]; answers: Array<ConversationAnswer | undefined> } {
  const api = useApi()
  const client = useQueryClient()
  const talk = useTalkAccess()
  const isTalk = talk.status === 'available'
  const list = useQuery({ ...conversationsQuery(api), enabled: isTalk, refetchInterval: CONVERSATIONS_MS, refetchIntervalInBackground: isOn })
  const before = useRef<ConversationListAnswer | undefined>(undefined)
  // stand-in-ok(device): which conversations this page reads once more, a state of the page itself and not a node's value
  const [ended, setEnded] = useState<readonly Ended[]>([])

  useEffect(() => {
    const stopped = conversationsEnded(before.current, list.data)
    before.current = list.data
    if (stopped.length === 0) return
    const since = Date.now()
    setEnded((now) => [...now.filter((one) => !stopped.some((other) => isSame(one.one, other))), ...stopped.map((one) => ({ one, since }))])
    // Read again now, and not at the next turn of the poll: a read that is in flight began before the list changed, and is cancelled for this one.
    for (const one of stopped) void client.refetchQueries({ queryKey: conversationQuery(api, one.org, one.team, one.talkWith).queryKey, exact: true })
  }, [list.data, client, api])

  const wanted = isTalk ? conversationsToRead(list.data, onScreen, ended.map((one) => one.one)) : []
  const results = useQueries({
    queries: wanted.map((one) => ({ ...conversationQuery(api, one.org, one.team, one.talkWith), refetchInterval: AWAITING_MS, refetchIntervalInBackground: isOn })),
    combine: (all) => all.map((one) => ({ data: one.data, answeredAt: Math.max(one.dataUpdatedAt, one.errorUpdatedAt) })),
  })

  // A conversation that stopped awaiting is let go once a read that began after it stopped has answered, whether it read or failed.
  useEffect(() => {
    const done = ended.filter((one) => results.some((result, index) => wanted[index] !== undefined && isSame(wanted[index], one.one) && result.answeredAt >= one.since))
    if (done.length > 0) setEnded((now) => now.filter((one) => !done.includes(one)))
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [results])

  return { wanted, answers: results.map((one) => one.data) }
}
