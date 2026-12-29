import type { Me } from '../api/clientApi'
import { useApi } from '../api/context'
import { meQuery } from '../api/queries'
import { mapReading, type Reading } from '../reading/reading'
import { useRead } from '../reading/useRead'
import { recoveriesOf, type Recovery } from './recoveries'
import { keysOfRootOrgs, type OrgKey } from './recoveryKeys'

/** The recovery key of each org this node holds the root key of, from the node's answer about the viewer (the same read as everything that shows the viewer), as a reading. */
export function useRecoveryKeys(): Reading<readonly OrgKey[]> {
  return mapReading(useRead(meQuery(useApi())), keysOfRootOrgs)
}

const ofRootOrgs = (me: Me): readonly Recovery[] => recoveriesOf(me).filter((one) => one.isRoot)

/** The recoveries that wait of those orgs, from the same answer. */
export function useStartedRecoveries(): Reading<readonly Recovery[]> {
  return mapReading(useRead(meQuery(useApi())), ofRootOrgs)
}
