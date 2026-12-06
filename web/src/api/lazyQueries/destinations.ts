// The queries of the page that lists where notices go, with the calls they make: both are fetched with the page, not with the script every page loads.
import { queryOptions } from '@tanstack/react-query'
import { destinationCalls } from '../calls/destinations'
import { ApiError, type ApiClient } from '../client'
import { DESTINATIONS_KEY, POLL_MS } from '../queries'

/** The browsers the node sends notices to. */
/** A node without Web Push (or without APNs) answers 404 for its list: it sends notices nowhere of that kind, which is an answer, not a failure. */
const emptyWhenAbsent = async <T>(read: () => Promise<T>, none: T): Promise<T> => {
  try {
    return await read()
  } catch (error) {
    if (error instanceof ApiError && error.status === 404) return none
    throw error
  }
}

export const pushSubscriptionsQuery = (api: ApiClient) => queryOptions({ queryKey: [...DESTINATIONS_KEY, 'browsers'], queryFn: () => emptyWhenAbsent(() => api.calls(destinationCalls).pushSubscriptions(), { subscriptions: [] }), refetchInterval: POLL_MS })

/** The apps (APNs tokens) the node sends notices to: the owner's. */
export const pushTokensQuery = (api: ApiClient) => queryOptions({ queryKey: [...DESTINATIONS_KEY, 'apps'], queryFn: () => emptyWhenAbsent(() => api.calls(destinationCalls).pushTokens(), { tokens: [] }), refetchInterval: POLL_MS })
