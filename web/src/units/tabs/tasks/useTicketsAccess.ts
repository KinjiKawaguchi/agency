// reading-exception(2027-01-31, #1733): read with the query's own result, not yet through the reading type
import { useQueries, useQuery } from '@tanstack/react-query'
import { ApiError } from '../../../api/client'
import { useApi } from '../../../api/context'
import { aboutQuery, meQuery, ticketsQuery } from '../../../api/queries'
import { guestOf } from '../../../guest/provisional'

/**
 * Whether this viewer is the owner of an org whose tickets the node gives. The node lists the `tickets` capability when it serves them, so a node that
 * does not is not asked; for one that does, the owner's read is the test (403 for anyone else, 404 for an org that is not theirs), and the screen then
 * shows nothing, not even that it exists. The read is the page's own (`ticketsQuery`), so opening the page asks nothing again. While it is being read the
 * answer is not known, which is not "no", and a failed read (a node that is down) is `unknown`: the owner does not lose the page in an outage.
 */
type AccessSummary = { status: 'loading' } | { status: 'none' } | { status: 'unknown'; error: Error } | { status: 'available'; orgs: readonly string[] }

export type OrgTicketsAccess = { status: 'loading' | 'none' | 'available' } | { status: 'unknown'; error: Error }
export type TicketsAccess = AccessSummary & { byOrg: ReadonlyMap<string, OrgTicketsAccess> }

/**
 * The node's answer to anyone who is not the owner, or has no such org: nothing to show, and nothing to say. The history's access says the same;
 * it is not imported from there, since importing the history's module here makes the bundler split the script every page loads in two.
 */
export const isNotTheOwner = (error: unknown): boolean => error instanceof ApiError && (error.status === 403 || error.status === 404)

export function useTicketsAccess(): TicketsAccess {
  const api = useApi()
  const me = useQuery(meQuery(api))
  // A member the node hosts is never the owner: nothing is asked of the node for them, what it says of itself included.
  const isGuest = me.data !== undefined && guestOf(me.data) !== undefined
  const about = useQuery({ ...aboutQuery(api), enabled: me.data !== undefined && !isGuest })
  const hasTickets = about.data?.capabilities.includes('tickets') === true
  const orgs = !hasTickets || isGuest ? [] : (me.data?.orgs ?? []) /* stand-in-ok(routing): the orgs to ask about once the viewer is read; the status below says it is not known yet */
  const reads = useQueries({ queries: orgs.map((org) => ticketsQuery(api, org.id)) })
  const byOrg = new Map(orgs.map((org, index): [string, OrgTicketsAccess] => {
    const read = reads[index]!
    const access: OrgTicketsAccess = isNotTheOwner(read.error) ? { status: 'none' }
      : read.data !== undefined ? { status: 'available' }
      : read.isPending ? { status: 'loading' }
      : read.error !== null ? { status: 'unknown', error: read.error } : { status: 'none' }
    return [org.id, access]
  }))
  if (me.isPending) return { byOrg, status: 'loading' }
  if (me.data === undefined && me.error !== null) return { byOrg, status: 'unknown', error: me.error }
  if (isGuest) return { byOrg, status: 'none' }
  if (about.isPending) return { byOrg, status: 'loading' }
  if (about.data === undefined && about.error !== null) return { byOrg, status: 'unknown', error: about.error }
  const readable = orgs.filter((org) => byOrg.get(org.id)?.status === 'available').map((org) => org.id)
  if (readable.length > 0) return { byOrg, status: 'available', orgs: readable }
  if (reads.some((read) => read.isPending)) return { byOrg, status: 'loading' }
  const failed = reads.flatMap((read) => (read.error === null ? [] : [read.error])).find((error) => !isNotTheOwner(error))
  return failed === undefined ? { byOrg, status: 'none' } : { byOrg, status: 'unknown', error: failed }
}
