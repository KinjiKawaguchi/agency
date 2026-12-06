// The queries of a page that loads on demand, with the calls they make: both are fetched with the page, not with the script every page loads. A call added to such a page is added here, and the first script does not grow.
import { infiniteQueryOptions } from '@tanstack/react-query'
import { historyCalls } from '../calls/history'
import type { ApiClient } from '../client'
import { POLL_MS } from '../queries'

/** How many entries of an org's history one read asks for: the node's own default, so a page is what the node gives when asked for none. */
export const HISTORY_PAGE = 200

/** An org's change history, a page at a time from the oldest: the next page asks for the entries after the last version read, while the node says there are more. */
export const historyQuery = (api: ApiClient, org: string) =>
  infiniteQueryOptions({
    queryKey: ['history', org],
    queryFn: ({ pageParam }) => api.calls(historyCalls).orgHistory(org, { ...(pageParam === undefined ? {} : { after: pageParam }), limit: HISTORY_PAGE }),
    initialPageParam: undefined as number | undefined,
    getNextPageParam: (last) => (last.more === true ? last.entries.at(-1)?.version : undefined),
    staleTime: 2 * POLL_MS,
  })
