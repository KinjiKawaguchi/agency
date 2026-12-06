// reading-exception(2027-01-31, #1733): read with the query's own result, not yet through the reading type
import { useQuery } from '@tanstack/react-query'
import { useApi } from '../api/context'
import { meQuery } from '../api/queries'

/** The name of an org as its owner wrote it; the org's id until the viewer is read. */
export function useOrgLabel(): (org: string) => string {
  const me = useQuery(meQuery(useApi()))
  return (org) => me.data?.orgs.find((one) => one.id === org)?.label ?? org
}
