import { useQuery, type QueryKey, type UseQueryOptions } from '@tanstack/react-query'
import { partial, type Missing, type Reading } from './reading'
import { useReading } from './useReading'

/**
 * A read, as a reading: the one way a screen reads the node inside a screen that is already there. It makes the read (`useQuery(options)`) and gives what it has shown so
 * far (`useReading`), so that no screen holds the query's own result, whose `data` is `undefined` while loading and while failed and which a count drawn from it would
 * show as none. An answer that says it has holes (a team that did not answer, a cut answer) is `partial`: `holes` names them, from the answer, and an answer with none
 * is `complete`.
 */
export function useRead<T, Key extends QueryKey = QueryKey>(options: UseQueryOptions<T, Error, T, Key>, holes?: (answer: T) => readonly Missing[]): Reading<T> {
  return withHoles(useReading(useQuery(options)), holes)
}

function withHoles<T>(reading: Reading<T>, holes: ((answer: T) => readonly Missing[]) | undefined): Reading<T> {
  if (holes === undefined || reading.status !== 'complete') return reading
  const missing = holes(reading.value)
  return missing.length === 0 ? reading : partial(reading.value, missing)
}

/** What a read has shown, with what a reading does not keep: the failure itself while an answer is held, and when the last answer and the last failure came. */
export interface ReadDetail<T> {
  reading: Reading<T>
  /** The failure of the last read, also while an answer is held (the reading then says only its words, as `refreshFailed`); nothing when the last read worked. */
  failure: Error | undefined
  /** When the last answer was read (0 before one): a change the owner waits for is shown until an answer newer than the owner's own comes. */
  readAt: number
  /** When the last read failed (0 if none has): a read that went again after a failure is pending, and this says it failed before. */
  failedAt: number
}

/**
 * A read, as a reading, for a screen that must tell a refusal from an outage even while it holds an answer (a refusal at any time takes a part away), or that acts on when
 * the answer was read. A screen that needs neither reads through `useRead`, whose `holes` are the same.
 */
export function useReadDetail<T, Key extends QueryKey = QueryKey>(options: UseQueryOptions<T, Error, T, Key>, holes?: (answer: T) => readonly Missing[]): ReadDetail<T> {
  const result = useQuery(options)
  const reading = withHoles(useReading(result), holes)
  return { reading, failure: result.error ?? undefined, readAt: result.dataUpdatedAt, failedAt: result.errorUpdatedAt }
}
