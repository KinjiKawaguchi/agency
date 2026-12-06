import { outcomesQuery } from '../../../api/lazyQueries/outcomes'
import { useOwnerAccess, type OwnerAccess } from '../../../reading/useOwnerAccess'

export { isNotTheOwner } from '../../../reading/useOwnerAccess'

/** The days the first read asks for, and the page opens on: a monthly figure usually has no number in 14 days. */
export const DEFAULT_DAYS = 90
export const OUTCOMES_PERIODS: readonly number[] = [30, 90]

/**
 * Whether this viewer is the owner whose numbers these are, found by reading them: the node answers 403 to anyone else (a read included) and 404 for an org that is not theirs.
 * No capability is asked for: the numbers are read from every node. See `useOwnerAccess` for the states.
 */
export type OutcomesAccess = OwnerAccess

export function useOutcomesAccess(): OutcomesAccess {
  return useOwnerAccess(undefined, (api, org) => outcomesQuery(api, org, DEFAULT_DAYS))
}
