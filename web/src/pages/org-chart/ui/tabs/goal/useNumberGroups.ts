import type { Kpi } from '../../../../../../../bindings/Kpi'
import { useApi } from '@/api/context'
import { kpiSourcesQuery } from '@/api/lazyQueries/kpiSources'
import { pluginSpecsQuery } from '@/api/lazyQueries/unitPlugins'
import { aboutQuery } from '@/api/queries'
import { useRead } from '@/reading/useRead'
import { groupsOf, ungrouped, type NumberGroup } from './numberGroups'

export interface NumberGroups {
  status: 'loading' | 'ready' | 'failed'
  /** Empty while loading. Without the sources (not known, or not read), one group of everything with no heading. */
  groups: NumberGroup[]
  /** A plugin's name as the node gives it; its id while the list of plugins does not name it. */
  nameOf: (plugin: string) => string
}

/** The numbers to choose from, grouped by the plugin each takes its values from. A node without the capability `kpiSources` is not asked, and the numbers stand in one list. */
export function useNumberGroups(org: string, kpis: readonly Kpi[]): NumberGroups {
  const api = useApi()
  const about = useRead(aboutQuery(api))
  const isLinking = about.status === 'complete' && about.value.capabilities.includes('kpiSources')
  const sources = useRead({ ...kpiSourcesQuery(api, org), enabled: isLinking })
  // The plugins' names are read only for numbers that a plugin gives.
  const specs = useRead({ ...pluginSpecsQuery(api), enabled: sources.status === 'complete' && sources.value.length > 0 })
  const names = new Map(specs.status === 'complete' ? specs.value.map((plugin) => [plugin.id, plugin.label]) : [])
  const nameOf = (plugin: string): string => names.get(plugin) ?? plugin
  const answer = (status: NumberGroups['status'], groups: NumberGroup[]): NumberGroups => ({ status, groups, nameOf })
  if (about.status === 'unreadable' || sources.status === 'unreadable') return answer('failed', ungrouped(kpis))
  if (about.status !== 'complete') return answer('loading', [])
  if (!isLinking) return answer('ready', ungrouped(kpis))
  if (sources.status !== 'complete') return answer('loading', [])
  if (sources.value.length > 0 && specs.status === 'unreadable') return answer('failed', ungrouped(kpis))
  if (sources.value.length > 0 && specs.status !== 'complete') return answer('loading', [])
  return answer('ready', groupsOf(kpis, sources.value))
}
