import { orgPluginsQuery, pluginSpecsQuery, unitPluginsQuery } from '@/api/lazyQueries/unitPlugins'
import type { OrgPlugins, PluginSpec, UnitPlugins } from '@/api/calls/unitPlugins'
import { useMemo } from 'react'
import { useI18n } from '@/i18n'
import { markedUnits } from './panelRules'
import { usePluginRead, type PluginRead } from './usePluginRead'

/** The panels of a unit: the plugins that are on and attached to it or to a unit above it, worded in the viewer's language. */
export function useUnitPlugins(org: string, unit: string): PluginRead<UnitPlugins> {
  const { locale } = useI18n()
  return usePluginRead((api) => unitPluginsQuery(api, org, unit, locale))
}

/** The org's attachments, as the node says them. */
export const useOrgPlugins = (org: string): PluginRead<OrgPlugins> => usePluginRead((api) => orgPluginsQuery(api, org))

const NONE: ReadonlySet<string> = new Set()

/** The units the tree marks: those the node says are marked, and none until it has said (a read that is not there is not a claim that no unit is marked). */
export function useMarkedUnits(org: string): ReadonlySet<string> {
  const read = useOrgPlugins(org)
  const answer = read.status === 'available' ? read.value : undefined
  return useMemo(() => (answer === undefined ? NONE : markedUnits(answer)), [answer])
}

/** The Goals tab calls attention to the rules it shows, including those inherited from above. */
export function useHasBrokenRule(org: string, units: readonly string[]): boolean {
  const read = useOrgPlugins(org)
  return read.status === 'available' && read.value.attachments.some((attachment) =>
    units.includes(attachment.unit) && (attachment.broken > 0 || attachment.marked === true),
  )
}

/** The node's plugins with what the owner may set when attaching one: read when a sheet that attaches opens, and kept as the node's list is. */
export const usePluginSpecs = (): PluginRead<PluginSpec[]> => usePluginRead((api) => pluginSpecsQuery(api))
