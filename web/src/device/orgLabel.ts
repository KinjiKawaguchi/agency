import { useApi } from '../api/context'
import { meQuery } from '../api/queries'
import { completeOf } from '../reading/reading'
import { useRead } from '../reading/useRead'

/** The name of an org as its owner wrote it; the org's id until the viewer is read. */
export function useOrgLabel(): (org: string) => string {
  const me = completeOf(useRead(meQuery(useApi())))
  return (org) => me?.orgs.find((one) => one.id === org)?.label ?? org
}
