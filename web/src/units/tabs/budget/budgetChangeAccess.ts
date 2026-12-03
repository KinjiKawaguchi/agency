import type { Me } from '../../../api/clientApi'

/** Only an answered owner identity on this org's root node grants a write control. */
export const canChangeBudget = (me: Me | undefined, org: string): boolean =>
  me !== undefined && me.guest === undefined && me.orgs.some(one => one.id === org && one.isRoot === true)
