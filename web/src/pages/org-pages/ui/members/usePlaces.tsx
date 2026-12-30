import type { OrgChart, OrgMembers } from '@/api/clientApi'
import { useApi } from '@/api/context'
import { wayTo } from '@/api/chartWay'
import { failureText } from '@/api/failure'
import { orgChartQuery } from '@/api/lazyQueries/chart'
import { Way } from '@/entities/participant'
import { useI18n } from '@/i18n'
import { completeOf, errorOf, type Reading } from '@/reading/reading'
import { useCapability } from '@/reading/useCapability'
import { useRead } from '@/reading/useRead'
import { Skeleton } from '@/shared/Skeleton'
import { Info } from '@/shared/ui/info'
import '@/i18n/areas/members'

/** Where someone is in the org, and what they head there, as its chart says. */
export interface Place {
  /** The units from the top of the org down to theirs; the org itself for one in no unit. Left out where the chart does not say it. */
  way?: readonly string[]
  /** Whether the chart that says it is still being read. */
  isReading?: true
  /** Whether they head the unit they are in, or the org for one in no unit. */
  isHead?: boolean
  /** The other units they head, by name. */
  alsoHeads?: readonly string[]
}

/** What a search over the list looks through: the name, and the whole way to the unit once it is known. */
export const textOf = (label: string, { way }: Place): string => (way === undefined ? label : `${label} ${way.join(' ')}`)

/** The org's chart, which says where everyone is and what they head: read only once `isNeeded`. */
export function useChart(org: string, isNeeded: boolean): Reading<OrgChart> {
  const api = useApi()
  return useRead({ ...orgChartQuery(api, org), enabled: isNeeded })
}

/** Whether the members answer names a unit, whose name only the chart gives. */
const namesUnits = ({ members, seats }: OrgMembers): boolean => [...members, ...seats].some((one) => one.unit !== undefined)

interface Placed {
  /** Given for a member, whom the chart has with what they head; a seat heads nothing. */
  member?: string
  unit?: string
  department?: string
}

/**
 * The place of one by what the members answer or the chart says of them. A department is a unit of the chart as well, by its id. A unit the chart does not have gives no named place.
 */
export function placeIn(chart: OrgChart, { member, unit, department }: Placed): Place {
  const at = unit ?? department
  const nameOf = (id: string) => chart.units.find((one) => one.id === id)?.label
  const names = at === undefined ? [chart.label] : wayTo(chart, at)?.map((one) => one.label)
  const way = names === undefined ? {} : { way: names }
  const heads = chart.members.find((one) => one.id === member)?.heads
  if (member === undefined || heads === undefined) return way
  const isHead = at === undefined ? chart.head === member : heads.includes(at)
  return { ...way, isHead, alsoHeads: heads.filter((id) => id !== at).map(nameOf).filter((name) => name !== undefined) }
}

/**
 * The place of each of an org's people (`members`, once they are read). The chart says it, and what they head: a node that has none is asked only for the names of the units its members are in.
 */
export function useChartOf(org: string, members: OrgMembers | undefined): { chart: Reading<OrgChart>; placeOf: (one: Placed) => Place } {
  const { t } = useI18n()
  const capability = useCapability('orgChart')
  const reportsChart = completeOf(capability) === true
  const hasChart = reportsChart || (members !== undefined && namesUnits(members))
  const chart = useChart(org, hasChart)
  const read = hasChart ? completeOf(chart) : undefined
  const placeOf = (one: Placed): Place => {
    const place = read === undefined ? undefined : placeIn(read, one)
    if (!reportsChart && capability.status !== 'loading' && place?.way === undefined && one.unit === undefined && one.department !== undefined) {
      return { ...place, way: [t.members.department(one.department)] }
    }
    return place ?? (hasChart && chart.status !== 'unreadable' ? { isReading: true } : {})
  }
  return { chart, placeOf }
}

/** Where someone is, under their name: the way to their unit, and what they head. */
export function PlaceLine({ place }: { place: Place }) {
  const text = useI18n().t.members
  if (place.isReading === true)
    return (
      <span className="mb-place" aria-busy="true">
        <Skeleton kind="short" />
      </span>
    )
  const { way, isHead, alsoHeads } = place
  const also = alsoHeads?.[0] === undefined ? undefined : { words: alsoHeads.length === 1 ? text.heads.also(alsoHeads[0]) : text.heads.alsoMany(alsoHeads.length), all: alsoHeads.join(', ') }
  if (way === undefined && isHead !== true && also === undefined) return null
  return (
    <span className="mb-place">
      {way === undefined ? null : (
        <Way way={way} more={
          <span className="mb-way-more">
            <Info label={text.fullWay} ellipsis>{way.join(' › ')}</Info>
          </span>
        } />
      )}
      {also === undefined ? null : <span title={also.all}>{also.words}</span>}
      {isHead === true ? <span>{text.heads.own}</span> : null}
    </span>
  )
}

/** Why the units have no names, where the chart that gives them could not be read. */
export function ChartUnread({ chart }: { chart: Reading<OrgChart> }) {
  const { t } = useI18n()
  if (chart.status !== 'unreadable') return null
  return (
    <p className="empty" role="alert">
      {t.loading.failed(t.members.units, failureText(t, errorOf(chart.failures)))}
    </p>
  )
}
