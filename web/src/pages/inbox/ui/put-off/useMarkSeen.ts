import { useQueryClient } from '@tanstack/react-query'
import { useEffect } from 'react'
import { requestHoldCalls } from '@/api/calls/requestHolds'
import { useApi } from '@/api/context'
import { TEAM_KEY } from '@/api/queries'
import type { DeskItem } from '@/entities/request'

/** How long a reply has to be in view before it counts as seen, in ms. */
const SEEN_AFTER_MS = 1200

/** Tells the node that the thread of a request in talk was seen, up to the newest message, once it has been in view for a moment. A mark that fails is not told: the reply stays new, and is marked the next time. */
export function useMarkSeen({ view: { org, team }, request, inTalk }: DeskItem, isInView: boolean): void {
  const api = useApi()
  const queryClient = useQueryClient()
  const newest = isInView && inTalk?.isUnread === true ? request.thread?.at(-1)?.at : undefined
  useEffect(() => {
    if (newest === undefined) return undefined
    const timer = setTimeout(() => {
      void api
        .calls(requestHoldCalls)
        .seen(org, team, request.id, newest)
        .then(() => queryClient.invalidateQueries({ queryKey: [...TEAM_KEY, org, team] }))
        .catch(() => undefined)
    }, SEEN_AFTER_MS)
    return () => clearTimeout(timer)
  }, [api, queryClient, org, team, request.id, newest])
}
