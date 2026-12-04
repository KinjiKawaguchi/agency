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
  const reading = useReading(useQuery(options))
  if (holes === undefined || reading.status !== 'complete') return reading
  const missing = holes(reading.value)
  return missing.length === 0 ? reading : partial(reading.value, missing)
}
