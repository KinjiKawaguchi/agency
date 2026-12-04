import { useApi } from '../api/context'
import { meQuery } from '../api/queries'
import { mapReading, type Reading } from '../reading/reading'
import { useRead } from '../reading/useRead'
import { keysOfRootOrgs, type OrgKey } from './recoveryKeys'

/** The recovery key of each org this node holds the root key of, from the node's answer about the viewer (the same read as everything that shows the viewer), as a reading. */
export function useRecoveryKeys(): Reading<readonly OrgKey[]> {
  return mapReading(useRead(meQuery(useApi())), keysOfRootOrgs)
}
