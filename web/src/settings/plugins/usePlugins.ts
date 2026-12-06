import { useQueryClient } from '@tanstack/react-query'
import { ApiError } from '../../api/errors'
import { useApi } from '../../api/context'
import { aboutQuery, meQuery } from '../../api/queries'
import type { ShownPlugin } from '../../api/pluginsAnswers'
import { guestOf } from '../../guest/provisional'
import { useRead } from '../../reading/useRead'
import { pluginsCalls } from '../../api/calls/plugins'

/** The key of the plugin list in the cache: the read, the switches that change one entry of it (the pane is given it), and a read made again after a failure. */
export const PLUGINS_KEY = ['plugins'] as const

/**
 * The owner's plugins, as far as the node has said them. `none` is a viewer who has no row: a member the node hosts, a node that does not list the capability
 * `plugins`, and anyone the node refuses the read (403). The row is `available` once the node lists the capability to a viewer it does not host, before the list is
 * read (`plugins` undefined), so that the row and its pane can say they wait; only the owner reads a node that is not hosting them, so a refusal is not expected
 * there, and takes the row away if it comes. `unknown` is a read that failed, also after an earlier answer, so that no list stays on screen behind a failure: the
 * owner keeps the row in an outage.
 */
export type PluginsAccess = { status: 'loading' } | { status: 'none' } | { status: 'unknown'; error: Error } | { status: 'available'; plugins: readonly ShownPlugin[] | undefined }

const isRefused = (error: unknown): boolean => error instanceof ApiError && error.status === 403

const errorOf = (failures: readonly { why: string; cause?: unknown }[]): Error => {
  const cause = failures[0]?.cause
  return cause instanceof Error ? cause : new Error(failures[0]?.why)
}

export function usePlugins(): PluginsAccess {
  const api = useApi()
  const queryClient = useQueryClient()
  const me = useRead(meQuery(api))
  // A member the node hosts is never the owner: nothing is asked of the node for them.
  const isGuest = me.status === 'complete' && guestOf(me.value) !== undefined
  const about = useRead({ ...aboutQuery(api), enabled: me.status === 'complete' && !isGuest })
  const hasPlugins = about.status === 'complete' && about.value.capabilities.includes('plugins')
  const list = useRead({ queryKey: PLUGINS_KEY, queryFn: () => api.calls(pluginsCalls).plugins(), enabled: hasPlugins && !isGuest })
  if (me.status === 'unreadable') return { status: 'unknown', error: errorOf(me.failures) }
  if (me.status !== 'complete') return { status: 'loading' }
  // Stryker disable next-line all: a hosted member's `about` is never asked, so without this line they would wait for ever, which leaves the row out the same way; this says why
  if (isGuest) return { status: 'none' }
  if (about.status === 'unreadable') return { status: 'unknown', error: errorOf(about.failures) }
  if (about.status !== 'complete') return { status: 'loading' }
  if (!hasPlugins) return { status: 'none' }
  if (list.status === 'unreadable') return isRefused(list.failures[0]?.cause) ? { status: 'none' } : { status: 'unknown', error: errorOf(list.failures) }
  if (list.status !== 'complete') return { status: 'available', plugins: undefined }
  if (list.refreshFailed !== undefined) {
    // The reading keeps only the words of a failure after an answer; the failure itself, which says its kind, is the query's.
    const failed = queryClient.getQueryState(PLUGINS_KEY)?.error ?? new Error(list.refreshFailed)
    return isRefused(failed) ? { status: 'none' } : { status: 'unknown', error: failed }
  }
  return { status: 'available', plugins: list.value }
}
