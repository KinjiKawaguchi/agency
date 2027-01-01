import type { QueryKey, UseQueryOptions } from '@tanstack/react-query'
import { errorOf, useReadDetail, type Missing, type Reading } from '@/shared/reading'
import { isNotTheOwner } from './useOutcomesAccess'

/** A read of numbers that are the owner's alone. */
export interface OwnersRead<T> {
  reading: Reading<T>
  /** The node's last word is a refusal: nothing of the read is shown, an answer it gave before included. */
  isRefused: boolean
  /** When the answer that is shown was read, where a later read failed for another reason; nothing while the answer is the last word. */
  keptFrom: number | undefined
}

/** Reads the owner's numbers, and tells a refusal from an outage also while an answer is held: the first takes the numbers away, the second keeps them with the time they were read. */
export function useOwnersRead<T, Key extends QueryKey = QueryKey>(options: UseQueryOptions<T, Error, T, Key>, holes?: (answer: T) => readonly Missing[]): OwnersRead<T> {
  const { reading, failure, readAt } = useReadDetail(options, holes)
  const isHeld = reading.status === 'complete' || reading.status === 'partial'
  const isRefused = isNotTheOwner(reading.status === 'unreadable' ? errorOf(reading.failures) : failure)
  return { reading, isRefused, keptFrom: isHeld && failure !== undefined && !isRefused ? readAt : undefined }
}
