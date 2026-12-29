import { hashKey, useQueries, type QueryKey, type UseQueryOptions } from '@tanstack/react-query'
import { useRef } from 'react'
import { readingOfQuery } from './useReading'
import type { Reading } from './reading'

/** What one part of a read has shown, and when it last answered, an answer or a failure (0 before either). */
export interface ReadPart<T> {
  reading: Reading<T>
  answeredAt: number
  /** The failure of the latest read of this part, also when an earlier answer is kept (the reading then says only that the refresh failed). */
  failure: Error | undefined
}

/** A failure a part gave, and when (see `useReading`). */
interface Said<T> {
  part: ReadPart<T>
  at: number
}

/**
 * A read that has a part for each of a list that may change in number (a conversation each): what each part has shown so far, as a reading, in the order of the queries. A
 * screen that lets a part go once a read that began after some moment has answered, whether it read or failed, takes `answeredAt`. It is worked out each render, as the parts
 * are few; `useReadings` makes one reading of the parts when the screen needs a whole. A part that failed with nothing read keeps its failure while it is asked again, as
 * `useReading` does and for its reason.
 */
export function useReadParts<T, Key extends QueryKey = QueryKey>(queries: readonly UseQueryOptions<T, Error, T, Key>[]): readonly ReadPart<T>[] {
  const latest = useQueries({
    queries: [...queries],
    combine: (all) => all.map((one) => ({ part: { reading: readingOfQuery(one), answeredAt: Math.max(one.dataUpdatedAt, one.errorUpdatedAt), failure: one.error ?? undefined }, errorUpdatedAt: one.errorUpdatedAt })),
  })
  const said = useRef(new Map<string, Said<T>>())
  return latest.map(({ part, errorUpdatedAt }, index): ReadPart<T> => {
    const key = hashKey((queries[index] as UseQueryOptions<T, Error, T, Key>).queryKey)
    if (part.reading.status === 'unreadable') said.current.set(key, { part, at: errorUpdatedAt })
    const kept = said.current.get(key)
    return part.reading.status === 'loading' && kept?.at === errorUpdatedAt ? kept.part : part
  })
}
