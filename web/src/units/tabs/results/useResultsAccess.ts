import { useQuery } from '@tanstack/react-query'
import type { TabAccess, TabProps } from '..'
import { useApi } from '../../../api/context'
import { outcomesQuery } from '../../../api/queries'
import { isNotTheOwner } from '../../../outcomes/useOutcomesAccess'

/**
 * Whether the viewer has the results tab: the org's numbers are the owner's alone, so an org whose numbers the node refuses to the viewer (403, 404) has no tab. It is the
 * tab's own read (`outcomesQuery`, which the tab shares), so a refusal at any time, a refresh and a retry of a failed read included, takes the tab away, and a read that
 * fails for another reason keeps it, with its failure and its retry in the frame.
 */
export function useResultsAccess({ org }: TabProps): TabAccess {
  const read = useQuery(outcomesQuery(useApi(), org, 90))
  if (isNotTheOwner(read.error)) return 'none'
  return read.isPending ? 'loading' : 'available'
}
