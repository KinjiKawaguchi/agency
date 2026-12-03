import type { TabAccess, TabProps } from '..'
import { useTicketsAccess } from '../../../tickets/useTicketsAccess'

/**
 * Whether the viewer has the tasks tab of a unit of this org: the tasks are the owner's alone (`useTicketsAccess`), so a guest, a node that does not list the capability
 * `tickets`, and an org whose tickets the node refuses to the viewer (403, 404) or does not list for them have no tab. The access is worked out across all of the viewer's
 * orgs, so the org's own answer is the one that decides, never another org's.
 */
export function useTasksAccess({ org }: Pick<TabProps, 'org'> & Partial<TabProps>): TabAccess {
  const access = useTicketsAccess()
  const own = access.byOrg.get(org)
  if (own !== undefined) return own.status
  // The org is not among those the node was asked about: the viewer, the node's capabilities or a guest decide, as they do for every org, and an org that is not the viewer's has none.
  return access.status === 'loading' || access.status === 'unknown' ? access.status : 'none'
}
