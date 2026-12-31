import type { Kpi } from '../../../../../../../bindings/Kpi'
import type { KpiSource } from '@/api/calls/kpiSources'

/** The numbers that can be chosen, under where they come from. `from` is left out while that is not known, and the group then has no heading. */
export interface NumberGroup {
  key: string
  from?: { plugin: string } | 'hand'
  kpis: Kpi[]
}

export const ungrouped = (kpis: readonly Kpi[]): NumberGroup[] => [{ key: 'all', kpis: [...kpis] }]

/** One group for each plugin the KPIs take numbers from, in the order of the KPIs, and after them the KPIs that take theirs from none. */
export function groupsOf(kpis: readonly Kpi[], sources: readonly KpiSource[]): NumberGroup[] {
  const pluginOf = new Map(sources.map((source) => [source.kpi, source.plugin]))
  const plugins = [...new Set(kpis.map((kpi) => pluginOf.get(kpi.id)))].filter((plugin) => plugin !== undefined)
  const byHand = kpis.filter((kpi) => !pluginOf.has(kpi.id))
  return [
    ...plugins.map((plugin) => ({ key: `plugin:${plugin}`, from: { plugin }, kpis: kpis.filter((kpi) => pluginOf.get(kpi.id) === plugin) })),
    ...(byHand.length === 0 ? [] : [{ key: 'hand', from: 'hand' as const, kpis: byHand }]),
  ]
}
