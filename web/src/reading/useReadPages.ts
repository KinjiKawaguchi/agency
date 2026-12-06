import { useInfiniteQuery, type InfiniteData, type QueryKey, type UseInfiniteQueryOptions } from '@tanstack/react-query'
import type { Reading } from './reading'
import { useReading } from './useReading'

/** What a read in pages has shown: the pages read as a reading, and what the screen needs to ask for the next one. */
export interface ReadPages<Page> {
  /** The pages read so far, oldest first: `complete` once the first has come, `unreadable` when it failed with nothing read. */
  reading: Reading<readonly Page[]>
  /** Whether the node says there are more pages after those read. */
  hasNextPage: boolean
  isFetchingNextPage: boolean
  /** The failure of a page asked for after those read, which leaves the pages read as they are; nothing when the last page asked for came. */
  moreFailure: Error | undefined
  fetchNextPage: () => void
}

/**
 * A read in pages, as a reading: the one way a screen reads a list the node gives a page at a time (`useInfiniteQuery`), so that no screen holds the query's own result.
 * The pages read are `complete` as soon as the first is (what was read is true as of then), and a page that fails after them is `moreFailure`, not a failure of the read.
 */
export function useReadPages<Page, Key extends QueryKey = QueryKey, Param = unknown>(options: UseInfiniteQueryOptions<Page, Error, InfiniteData<Page, unknown>, Key, Param>): ReadPages<Page> {
  const result = useInfiniteQuery(options)
  const reading = useReading({ data: result.data?.pages, error: result.error, isPlaceholderData: result.isPlaceholderData, errorUpdatedAt: result.errorUpdatedAt })
  return {
    reading,
    hasNextPage: result.hasNextPage,
    isFetchingNextPage: result.isFetchingNextPage,
    moreFailure: result.isFetchNextPageError ? (result.error ?? undefined) : undefined,
    fetchNextPage: () => void result.fetchNextPage(),
  }
}
