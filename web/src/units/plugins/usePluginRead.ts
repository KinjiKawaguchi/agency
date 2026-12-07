import type { QueryKey, UseQueryOptions } from '@tanstack/react-query'
import type { ApiClient } from '../../api/client'
import { useApi } from '../../api/context'
import { meQuery } from '../../api/queries'
import { guestOf } from '../../guest/provisional'
import { completeOf, errorOf } from '../../reading/reading'
import { useCapability } from '../../reading/useCapability'
import { isNotTheOwner } from '../../reading/useOwnerAccess'
import { useRead, useReadDetail } from '../../reading/useRead'

/**
 * What the viewer has of a read of the owner's plugins: `loading` while that is being found out, `none` when they are not to have it (a member the node hosts, a node that does not list the
 * capability `plugins`, a refusal at any time), `unknown` with the failure when the read failed for another reason (the owner keeps what they have in an outage, and an answer
 * that cannot be refreshed is not kept on screen behind a failure), and `available` with the answer.
 */
export type PluginRead<T> = { status: 'loading' } | { status: 'none' } | { status: 'unknown'; error: Error } | { status: 'available'; value: T }

/**
 * The sequence every plugin read follows: the viewer, who is never a member the node hosts (nothing is asked of the node for them), the node's capability list, then the read itself,
 * which only the owner is answered (403 for anyone else, 404 for an org that is not theirs).
 */
export function usePluginRead<T, Key extends QueryKey>(readOf: (api: ApiClient) => UseQueryOptions<T, Error, T, Key>): PluginRead<T> {
  const api = useApi()
  const me = useRead(meQuery(api))
  const viewer = completeOf(me)
  const isGuest = viewer !== undefined && guestOf(viewer) !== undefined
  const capability = useCapability('plugins', { enabled: viewer !== undefined && !isGuest })
  const isOffered = completeOf(capability) === true
  const { reading, failure } = useReadDetail({ ...readOf(api), enabled: isOffered })
  if (me.status === 'unreadable') return { status: 'unknown', error: errorOf(me.failures) }
  if (me.status !== 'complete') return { status: 'loading' }
  if (isGuest) return { status: 'none' }
  if (capability.status === 'unreadable') return { status: 'unknown', error: errorOf(capability.failures) }
  if (capability.status !== 'complete') return { status: 'loading' }
  if (!isOffered) return { status: 'none' }
  if (isNotTheOwner(failure)) return { status: 'none' }
  if (reading.status === 'unreadable') return { status: 'unknown', error: errorOf(reading.failures) }
  if (reading.status !== 'complete') return { status: 'loading' }
  // The reading keeps only the words of a failure after an answer; the failure itself, which says its kind, is the query's.
  if (reading.refreshFailed !== undefined) return { status: 'unknown', error: failure ?? new Error(reading.refreshFailed) }
  return { status: 'available', value: reading.value }
}
