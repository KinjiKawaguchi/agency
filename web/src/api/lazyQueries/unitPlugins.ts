// The queries of a unit's plugins, with the calls they make: fetched with the page that draws them, not with the script every page loads. A write of an attachment makes both stale.
import { queryOptions } from '@tanstack/react-query'
import { unitPluginsCalls } from '../calls/unitPlugins'
import type { Locale } from '../../i18n/locale'
import type { ApiClient } from '../client'
import { POLL_MS } from '../queries'

/** The key every plugin read of an org starts with, so that one attach or detach makes a unit's panels and the org's marks stale together. */
export const unitPluginsKeyOf = (org: string) => ['unitPlugins', org] as const

/**
 * A unit's panels, in the viewer's language: the node words a built-in plugin's parts in the language asked for, so a change of language is a different read. The node reads a plugin on
 * its own interval and keeps the last good answer, so the page asks again as often as it asks for the org's other numbers.
 */
export const unitPluginsQuery = (api: ApiClient, org: string, unit: string, lang: Locale) =>
  queryOptions({ queryKey: [...unitPluginsKeyOf(org), 'panels', unit, lang], queryFn: () => api.calls(unitPluginsCalls).unitPlugins(org, unit, lang), refetchInterval: POLL_MS })

/** The node's plugins with their rules and settings, for the sheets that attach one. */
export const pluginSpecsQuery = (api: ApiClient) => queryOptions({ queryKey: ['pluginSpecs'], queryFn: () => api.calls(unitPluginsCalls).pluginSpecs() })

/** The org's attachments with the node's `marked` for each unit. */
export const orgPluginsQuery = (api: ApiClient, org: string) =>
  queryOptions({ queryKey: [...unitPluginsKeyOf(org), 'marks'], queryFn: () => api.calls(unitPluginsCalls).orgPlugins(org), refetchInterval: POLL_MS })
