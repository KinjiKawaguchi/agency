// reading-exception(2027-01-31, #1733): read with the query's own result, not yet through the reading type
import { useQuery } from '@tanstack/react-query'
import { useEffect, useState } from 'react'
import type { ConversationListAnswer } from '../api/conversationAnswers'
import { useApi } from '../api/context'
import { ApiError } from '../api/errors'
import { talkCalls } from '../api/calls/talk'

/** The pause after the last key before the node is asked: one call for what was typed, not one for each letter. */
export const SEARCH_PAUSE_MS = 300

/** The most the node takes of the words searched for (docs/protocol.md): the field takes no more. */
export const SEARCH_MOST_CHARACTERS = 100

/** The words of a search as they are sent: trimmed, and none when there is nothing but white space. */
export const wordsOfSearch = (typed: string): string => typed.trim()

function useAfterPause(value: string): string {
  const [paused, setPaused] = useState(value)
  useEffect(() => {
    const timer = setTimeout(() => setPaused(value), SEARCH_PAUSE_MS)
    return () => clearTimeout(timer)
  }, [value])
  return paused
}

export type NodeSearch =
  /** Nothing is searched for: the list is the list as it was read. */
  | { status: 'off' }
  /** The words typed are waiting for their pause, or the node has not answered yet. */
  | { status: 'searching' }
  /** The node has no such route (404): as a node that does not list the search, the names and teams are filtered on this side. */
  | { status: 'unsupported' }
  | { status: 'found'; answer: ConversationListAnswer }
  | { status: 'failed'; error: Error; retry: () => void }

/**
 * The node's search of the names, the teams and the messages, for the words typed, after a pause. The words go in the body of the call and are the key of a read kept only in
 * this page's memory. Only the answer for the words as they stand is ever used: an older answer that arrives late is another read.
 */
export function useNodeSearch(typed: string, isOffered: boolean): NodeSearch {
  const api = useApi()
  const words = wordsOfSearch(typed)
  const paused = useAfterPause(words)
  const isAsked = isOffered && words !== '' && [...words].length <= SEARCH_MOST_CHARACTERS
  const read = useQuery({ queryKey: ['conversationSearch', paused], queryFn: () => api.calls(talkCalls).searchConversations(paused), enabled: isAsked && paused !== '', retry: false, staleTime: 5_000 })
  if (!isAsked) return { status: 'off' }
  if (paused !== words) return { status: 'searching' }
  if (read.data !== undefined) return { status: 'found', answer: read.data }
  if (read.error instanceof ApiError && read.error.status === 404) return { status: 'unsupported' }
  if (read.error !== null) return { status: 'failed', error: read.error, retry: () => void read.refetch() }
  return { status: 'searching' }
}
