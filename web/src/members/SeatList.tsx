import type { ReactNode } from 'react'
import type { OrgParty } from '../api/clientApi'
import { useApi } from '../api/context'
import { failureText } from '../api/failure'
import { orgChartQuery } from '../api/lazyQueries/chart'
import { useI18n } from '../i18n'
import { completeOf, errorOf } from '../reading/reading'
import { useRead } from '../reading/useRead'
import { Skeleton } from '../shared/Skeleton'
import { PartyList } from './PartyList'
import '../i18n/areas/orgUnits'

interface Props {
  org: string
  seats: readonly OrgParty[]
  labels: ReadonlyMap<string, string>
  empty: string
  actionOf?: (seat: OrgParty) => ReactNode
}

/** The seats no one has taken. A seat placed in a unit is said by that unit's name, which the org's chart gives: the chart is read only where a seat names a unit. */
export function SeatList(props: Props) {
  return props.seats.some((seat) => seat.unit !== undefined) ? <SeatsInUnits {...props} /> : <PartyList parties={props.seats} labels={props.labels} empty={props.empty} actionOf={props.actionOf} />
}

function SeatsInUnits({ org, seats, labels, empty, actionOf }: Props) {
  const { t } = useI18n()
  const api = useApi()
  const chart = useRead(orgChartQuery(api, org))
  const units = completeOf(chart)?.units
  const placeOf = (seat: OrgParty, department: string | undefined) => {
    if (seat.unit === undefined) return department
    if (chart.status === 'unreadable') return undefined
    if (units === undefined) return <span aria-busy="true"><Skeleton kind="short" /></span>
    // A chart that does not have the unit (the members answer is the newer one) says no place for the seat.
    return units.find((unit) => unit.id === seat.unit)?.label
  }
  return (
    <>
      {chart.status === 'unreadable' ? <p className="empty" role="alert">{t.loading.failed(t.orgUnits.what, failureText(t, errorOf(chart.failures)))}</p> : null}
      <PartyList parties={seats} labels={labels} empty={empty} placeOf={placeOf} actionOf={actionOf} />
    </>
  )
}
