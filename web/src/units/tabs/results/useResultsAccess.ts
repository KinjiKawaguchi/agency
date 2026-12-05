import { useState } from 'react'
import type { TabAccess, TabProps } from '..'
import { useApi } from '../../../api/context'
import { outcomesQuery } from '../../../api/queries'
import { isNotTheOwner } from '../../../outcomes/useOutcomesAccess'
import { useReadDetail } from '../../../reading/useRead'

/**
 * Whether the viewer has the results tab: the org's numbers are the owner's alone, so an org whose numbers the node refuses to the viewer (403, 404) has no tab. It is the
 * tab's own read (`outcomesQuery`, which the tab shares), so a refusal at any time, a refresh and a retry of a failed read included, takes the tab away, and a read that
 * fails for another reason keeps it, with its failure and its retry in the frame.
 */
export function useResultsAccess({ org }: TabProps): TabAccess {
  const { reading, failure, failedAt } = useReadDetail(outcomesQuery(useApi(), org, 90))
  // A read that goes again after it failed (a tab that mounts on the same query reads it again) is pending with no error until it answers: the refusal already seen
  // stays until numbers arrive, and a read that failed before is not "loading" again, so the page does not take the row away and unmount the tab that is reading.
  const [refusedOf, setRefusedOf] = useState<string | undefined>(undefined)
  const isRefused = refusedOf === org
  if (isNotTheOwner(failure)) {
    if (!isRefused) setRefusedOf(org)
    return 'none'
  }
  if (reading.status === 'complete') {
    if (isRefused) setRefusedOf(undefined)
    return 'available'
  }
  if (isRefused) return 'none'
  // Here the reading is not whole and the refusal is not the node's: it is still being asked if no read has failed, and otherwise it failed for another reason.
  return failedAt === 0 ? 'loading' : 'available'
}
