import type { OrgChart } from '@/api/clientApi'

/** Disambiguate equal names. An external party that the chart does not name keeps its node id. */
function names(items: ReadonlyArray<{ id: string; label: string }>) {
  const counts = new Map<string, number>()
  // stand-in-ok(index): each occurrence adds one to the local count for that label
  for (const { label } of items) counts.set(label, (counts.get(label) ?? 0) + 1)
  const byId = new Map(items.map(({ id, label }) => [id, counts.get(label) === 1 ? label : `${label} (${id})`]))
  return (id: string) => byId.get(id) ?? id
}

export const labelsOf = (chart: OrgChart) => ({
  unit: names(chart.units),
  // stand-in-ok(optional): the chart names only the measures used by targets
  kpi: names(chart.kpis ?? []),
  // stand-in-ok(optional): the chart omits seats when there are none
  party: names([...chart.members, ...(chart.seats ?? [])]),
  org: chart.label,
})
export type Labels = ReturnType<typeof labelsOf>
