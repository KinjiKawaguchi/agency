import { useQueryClient, type QueryClient } from '@tanstack/react-query'
import { useEffect, useRef } from 'react'
import { ApiError } from '../api/errors'
import type { ConversationListAnswer } from '../api/conversationAnswers'
import { useApi } from '../api/context'
import { CONVERSATIONS_KEY } from '../api/queries'
import { talkCalls } from '../api/calls/talk'

/**
 * The clients (one for a page) whose node has refused the read mark to this account (403): no more are sent for as long as the page lives, and no count is drawn that the node did
 * not give. It is not kept in the client's cache, whose entries nothing observes go after a few minutes.
 */
const refused = new WeakSet<QueryClient>()

interface Place {
  org: string
  team: string
  talkWith: string
}

const isPlace = (one: { org: string; team: string; talkWith: string }, place: Place): boolean => one.org === place.org && one.team === place.team && one.talkWith === place.talkWith

/** The list with the node's count put in the row of one agent, and every other row as it was. */
const withUnread = (list: ConversationListAnswer, place: Place, unread: number): ConversationListAnswer => ({ ...list, agents: list.agents.map((one) => (isPlace(one, place) ? { ...one, unread } : one)) })

/**
 * Moves the account's read mark of a conversation to its newest entry once that entry has been on the screen, and puts the count the node answers into the list (and into the
 * results of a search that are kept), never a count of its own. It sends once for each newest entry. A refusal (403) stops it for good; an entry the node does not hold (404) is
 * let go; any other failure is silent, and the mark is tried again for the next newest entry or when the conversation is opened again.
 */
export function useReadMark({ place, newest, isOnScreen, isOffered }: { place: Place; newest: string | undefined; isOnScreen: boolean; isOffered: boolean }): void {
  const api = useApi()
  const queryClient = useQueryClient()
  const sent = useRef<string | undefined>(undefined)
  const { org, team, talkWith } = place
  useEffect(() => {
    if (!isOffered || !isOnScreen || newest === undefined || sent.current === newest || refused.has(queryClient)) return
    sent.current = newest
    const where = { org, team, talkWith }
    void api.calls(talkCalls).markConversationRead(org, team, talkWith, newest).then(
      (unread) => {
        queryClient.setQueryData<ConversationListAnswer>(CONVERSATIONS_KEY, (list) => (list === undefined ? list : withUnread(list, where, unread)))
        queryClient.setQueriesData<ConversationListAnswer>({ queryKey: ['conversationSearch'] }, (list) => (list === undefined ? list : withUnread(list, where, unread)))
      },
      (error: unknown) => {
        if (error instanceof ApiError && error.status === 403) refused.add(queryClient)
        // A 404 is an entry the node does not hold: it stays let go. Any other failure is tried again with the next newest entry.
        else if (!(error instanceof ApiError && error.status === 404)) sent.current = undefined
      },
    )
  }, [api, queryClient, isOffered, isOnScreen, newest, org, team, talkWith])
}
