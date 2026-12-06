import { ticketsQuery } from '../../../api/lazyQueries/tickets'
import { useOwnerAccess, type OrgAccess, type OwnerAccessByOrg } from '../../../reading/useOwnerAccess'

/**
 * Whether this viewer is the owner of an org whose tickets the node gives: the node lists the `tickets` capability when it serves them, and the read is the page's own
 * (`ticketsQuery`), so opening the page asks nothing again. `byOrg` is the same for each org, so that a page can keep an org whose read failed next to one that answered. See
 * `useOwnerAccess` for the states.
 */
export type OrgTicketsAccess = OrgAccess
export type TicketsAccess = OwnerAccessByOrg

export function useTicketsAccess(): TicketsAccess {
  return useOwnerAccess('tickets', ticketsQuery)
}
