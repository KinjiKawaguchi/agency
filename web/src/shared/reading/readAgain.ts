import type { QueryClient, QueryKey } from '@tanstack/react-query'

/**
 * A screen's "read again" for a read that failed with nothing read: the read starts over, as a read never asked, so `useReading` shows it as not read yet (a bar) until
 * it answers or fails again. A poll or a focus asks again too, and the failure stays on screen then (`useReading`); only a reset tells TanStack that the person asked, by
 * putting the time of the read's last failure back to 0. A read under the key that has an answer is left as it is: its answer stays the screen's, and a button of another
 * screen does not take it away. The reads in use under the key are asked at once, even while a retry of theirs is under way.
 */
export function readAgain(queryClient: QueryClient, queryKey: QueryKey): Promise<void> {
  return queryClient.resetQueries({ queryKey, predicate: (query) => query.state.data === undefined })
}
