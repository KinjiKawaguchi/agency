import type { QueryKey, UseQueryOptions } from '@tanstack/react-query'
import { ApiError, type ApiClient } from '@/api/client'
import type { Me } from '@/api/clientApi'
import { useApi } from '@/api/context'
import { meQuery } from '@/api/queries'
import { guestOf } from './provisional'
import { completeOf, errorOf, type Reading } from '@/reading/reading'
import { useCapability } from '@/reading/useCapability'
import { useRead } from '@/reading/useRead'
import { useReadParts, type ReadPart } from '@/reading/useReadParts'

/**
 * Whether the viewer is the owner of what a page shows, and the node says it has it. `loading` while that is being read, which is not "no"; `unknown` with the failure when a
 * read failed (a node that is down), which is not "no" either, since the owner must not lose the page in an outage; `none` when the node refuses the viewer, has not got it, or the
 * viewer is a member the node hosts; `available` with the orgs whose read the node answered.
 */
export type OwnerAccess = { status: 'loading' } | { status: 'none' } | { status: 'unknown'; error: Error } | { status: 'available'; orgs: readonly string[] }

/** The same for one org, for a page that lets the viewer pick among the orgs. */
export type OrgAccess = { status: 'loading' | 'none' | 'available' } | { status: 'unknown'; error: Error }

export type OwnerAccessByOrg = OwnerAccess & { byOrg: ReadonlyMap<string, OrgAccess> }

/** The node's answer to anyone who is not the owner, or has no such org: nothing to show, and nothing to say. */
export const isNotTheOwner = (error: unknown): boolean => error instanceof ApiError && (error.status === 403 || error.status === 404)

/** What the read of one org says: a refusal at any time (a refresh after an answer included) takes the org away, and a failure of another kind keeps it unknown. */
function orgAccessOf({ reading, failure }: ReadPart<unknown>): OrgAccess {
  if (isNotTheOwner(failure)) return { status: 'none' }
  if (reading.status === 'unreadable') return { status: 'unknown', error: errorOf(reading.failures) }
  return { status: reading.status === 'loading' ? 'loading' : 'available' }
}

/** One answer of the org reads: as soon as one org is readable the page is available; while one is still asked it is not known; a failure that is not a refusal is unknown. */
function summaryOf(asked: readonly { id: string; access: OrgAccess }[]): OwnerAccess {
  const readable = asked.filter(({ access }) => access.status === 'available').map(({ id }) => id)
  if (readable.length > 0) return { status: 'available', orgs: readable }
  if (asked.some(({ access }) => access.status === 'loading')) return { status: 'loading' }
  const failed = asked.map(({ access }) => access).find((access) => access.status === 'unknown')
  return failed?.status === 'unknown' ? { status: 'unknown', error: failed.error } : { status: 'none' }
}

/** What is known before any org is asked: the viewer, then the node's capability. `undefined` when the orgs are to be asked. */
function beforeTheOrgs(me: Reading<Me>, isGuest: boolean, capability: Reading<boolean>, isCapabilityNeeded: boolean): OwnerAccess | undefined {
  if (me.status === 'unreadable') return { status: 'unknown', error: errorOf(me.failures) }
  if (me.status !== 'complete') return { status: 'loading' }
  if (isGuest) return { status: 'none' }
  if (!isCapabilityNeeded) return undefined
  if (capability.status === 'unreadable') return { status: 'unknown', error: errorOf(capability.failures) }
  return capability.status === 'complete' ? undefined : { status: 'loading' }
}

/**
 * The sequence every page that is the owner's alone follows: the viewer (`/api/me`), a member the node hosts is never the owner (nothing is asked of the node for them, what it says
 * of itself included), the node's capability list (`/api/about`) when the page needs one, then one read for each org whose answer is the test (403 for anyone else, 404 for an org
 * that is not theirs). `capability` is the name the node lists when it serves the page, so a node that does not is not asked; `readOf` is the read of one org, the page's own where
 * it has one, so that opening the page asks nothing again.
 */
export function useOwnerAccess<T, Key extends QueryKey>(
  capabilityName: string | undefined,
  readOf: (api: ApiClient, org: string) => UseQueryOptions<T, Error, T, Key>,
): OwnerAccessByOrg {
  const api = useApi()
  const me = useRead(meQuery(api))
  const viewer = completeOf(me)
  const isGuest = viewer !== undefined && guestOf(viewer) !== undefined
  const isCapabilityNeeded = capabilityName !== undefined
  // Stryker disable next-line StringLiteral: the name only fills the call when no capability is needed, and the read is then not enabled, so no name is ever asked
  const capability = useCapability(capabilityName ?? '' /* stand-in-ok(routing): never asked, the read is not enabled without a capability */, { enabled: isCapabilityNeeded && viewer !== undefined && !isGuest })
  const isOffered = !isCapabilityNeeded || completeOf(capability) === true
  const orgs = isGuest || !isOffered ? [] : (viewer?.orgs ?? []) /* stand-in-ok(routing): the orgs to ask about once the viewer and the node are read; the status says it is not known yet */
  const parts = useReadParts(orgs.map((org) => readOf(api, org.id)))
  const asked = orgs.map((org, index) => ({ id: org.id, access: orgAccessOf(parts[index] as ReadPart<unknown>) }))
  const byOrg = new Map(asked.map(({ id, access }): [string, OrgAccess] => [id, access]))
  return { ...(beforeTheOrgs(me, isGuest, capability, isCapabilityNeeded) ?? summaryOf(asked)), byOrg }
}
