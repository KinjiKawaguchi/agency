import { useQueries, type QueryKey, type UseQueryOptions } from '@tanstack/react-query'
import { readingOfQuery } from './useReading'
import type { Reading } from './reading'

/** What one part of a read has shown, and when it last answered, an answer or a failure (0 before either). */
export interface ReadPart<T> {
  reading: Reading<T>
  answeredAt: number
  /** The failure of the latest read of this part, also when an earlier answer is kept (the reading then says only that the refresh failed). */
  failure: Error | undefined
}

/**
 * A read that has a part for each of a list that may change in number (a conversation each): what each part has shown so far, as a reading, in the order of the queries. A
 * screen that lets a part go once a read that began after some moment has answered, whether it read or failed, takes `answeredAt`. It is worked out each render, as the parts
 * are few; `useReadings` makes one reading of the parts when the screen needs a whole.
 */
export function useReadParts<T, Key extends QueryKey = QueryKey>(queries: readonly UseQueryOptions<T, Error, T, Key>[]): readonly ReadPart<T>[] {
  return useQueries({
    queries: [...queries],
    combine: (all) => all.map((one): ReadPart<T> => ({ reading: readingOfQuery(one), answeredAt: Math.max(one.dataUpdatedAt, one.errorUpdatedAt), failure: one.error ?? undefined })),
  })
}
