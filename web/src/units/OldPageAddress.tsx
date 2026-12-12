import { Navigate } from '@tanstack/react-router'
import { useApi } from '../api/context'
import type { OrgChart } from '../api/clientApi'
import { meQuery } from '../api/queries'
import { orgChartQuery } from '../api/lazyQueries/chart'
import { completeOf } from '../reading/reading'
import { useRead } from '../reading/useRead'
import { useOrgChoice } from '../shared/orgChoice'
import { Loading, Skeleton } from '../shared/Skeleton'
import type { UnitTab } from './unitTabs'

/** The top unit of a chart, when it has one: a unit whose parent the chart does not have is a top unit, as the tree draws it. Two or more tops name no one unit. */
export function topUnitOf(chart: OrgChart): string | undefined {
  const ids = new Set(chart.units.map((unit) => unit.id))
  const tops = chart.units.filter((unit) => unit.parent === undefined || !ids.has(unit.parent))
  return tops.length === 1 ? tops[0]?.id : undefined
}

function Waiting() {
  return (
    <Loading>
      <Skeleton kind="title" />
      <Skeleton />
    </Loading>
  )
}

/** The unit page of the org's top unit, at `tab`, once the chart has answered; the org's tree, at `tab`, when it has no one top or could not be read. */
function ToTopUnit({ org, tab }: { org: string; tab: UnitTab }) {
  const api = useApi()
  const chart = useRead(orgChartQuery(api, org))
  if (chart.status === 'loading' || chart.status === 'partial') return <Waiting />
  const unit = chart.status === 'complete' ? topUnitOf(chart.value) : undefined
  return <Navigate to="/org/{-$org}/{-$unit}" params={{ org, unit }} search={{ tab }} replace />
}

/**
 * Where an address of a page the unit page took over leads (`/overview`, `/people`, `/live`, `/tickets`, `/outcomes`): the tab of the org's top unit that has what the page
 * had. The org is the one the address names, else the first of the orgs the org screen shows: the one it has chosen, or the account's first.
 */
export function OldPageAddress({ org, tab }: { org: string | undefined; tab: UnitTab }) {
  const api = useApi()
  const me = useRead(meQuery(api))
  const choice = useOrgChoice(completeOf(me), 'org')
  const chosen = org ?? choice.shown[0]
  if (chosen !== undefined) return <ToTopUnit org={chosen} tab={tab} />
  if (me.status === 'loading' || me.status === 'partial') return <Waiting />
  return <Navigate to="/org/{-$org}/{-$unit}" params={{ org: undefined, unit: undefined }} search={{ tab }} replace />
}
