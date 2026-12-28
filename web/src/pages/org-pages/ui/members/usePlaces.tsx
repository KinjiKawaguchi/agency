import type { ReactNode } from 'react'
import type { OrgChart, OrgMembers } from '@/api/clientApi'
import { useApi } from '@/api/context'
import { failureText } from '@/api/failure'
import { orgChartQuery } from '@/api/lazyQueries/chart'
import { useI18n } from '@/i18n'
import { completeOf, errorOf, type Reading } from '@/reading/reading'
import { useRead } from '@/reading/useRead'
import { Skeleton } from '@/shared/Skeleton'
import '@/i18n/areas/members'
import '@/i18n/areas/orgUnits'

/** Where someone is in the org: what stands under their name, and its words once they are known, to be looked for. */
export interface Place {
  shown: ReactNode
  words: string | undefined
}

/** What a search over the list looks through: the name, and the place once its words are known. */
export const textOf = (label: string, { words }: Place): string => (words === undefined ? label : `${label} ${words}`)

/** The org's chart, which gives the names of the units and the agents: read only once `isNeeded`. */
export function useChart(org: string, isNeeded: boolean): Reading<OrgChart> {
  const api = useApi()
  return useRead({ ...orgChartQuery(api, org), enabled: isNeeded })
}

/** Whether the members answer names a unit, whose name only the chart gives. */
export const namesUnits = ({ members, seats }: OrgMembers): boolean => [...members, ...seats].some((one) => one.unit !== undefined)

/** The place of each: its unit by the unit's name, or its department. A chart that does not have the unit (the members answer is the newer one), or could not be read, gives no place. */
export function usePlaceOf(chart: Reading<OrgChart>): (one: { unit?: string; department?: string }) => Place {
  const { t } = useI18n()
  const units = completeOf(chart)?.units
  return ({ unit, department }) => {
    const words = unit === undefined ? (department === undefined ? undefined : t.members.department(department)) : units?.find((one) => one.id === unit)?.label
    if (unit === undefined || units !== undefined || chart.status === 'unreadable') return { shown: words, words }
    return { shown: <span aria-busy="true"><Skeleton kind="short" /></span>, words: undefined }
  }
}

/** Why the units have no names, where the chart that gives them could not be read. */
export function ChartUnread({ chart }: { chart: Reading<OrgChart> }) {
  const { t } = useI18n()
  if (chart.status !== 'unreadable') return null
  return (
    <p className="empty" role="alert">
      {t.loading.failed(t.orgUnits.what, failureText(t, errorOf(chart.failures)))}
    </p>
  )
}
