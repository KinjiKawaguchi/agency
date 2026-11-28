import { useQuery, useQueries, useSuspenseQuery, type UseQueryResult } from '@tanstack/react-query'
import { Link, useNavigate } from '@tanstack/react-router'
import { useDeferredValue } from 'react'
import { useApi } from '../api/context'
import type { Me, OrgChart } from '../api/clientApi'
import { aboutQuery, orgChartQuery, orgDefinitionQuery, useSuspenseTeamStates } from '../api/queries'
import { isInUnits, type OrgChartAnswer } from '../api/orgChartAnswers'
import type { Team } from '../api/teams'
import { isNotTheOwner } from '../history/useHistoryAccess'
import { useI18n } from '../i18n'
import { AllOrgsPeopleChart, type OrgOfAll } from '../orgchart/AllOrgsPeopleChart'
import { mineOfOrg } from '../orgchart/mine'
import type { Mine } from './tree'
import { OrgPeopleChart } from '../orgchart/OrgPeopleChart'
import { Region } from '../shared/Region'
import { OrgChartSkeleton } from './OrgChartSkeleton'
import { OrgChartViewer } from './OrgChartViewer'
import { AllOrgsTree, OrgTree } from './OrgTree'
import { buildAllOrgsTree, buildOrgTree } from './tree'
import './org.css'
import '../i18n/areas/org'

/** The value of the organization menu that draws every org in one chart. */
export const ALL_ORGS = 'all'

interface OrgChartPageProps {
  /** The organization to draw, or `all` for every one; every one when the viewer belongs to several and none is named, else their only one. */
  org: string | undefined
  /** The department to focus on; the whole organization when absent. */
  unit: string | undefined
}

interface ChartProps {
  me: Me
  teams: readonly Team[]
  /** The `org/team` keys of the teams still being read. */
  loading: ReadonlySet<string>
  onChoose: (org: string) => void
}

/** Every org of the account in one chart, under the account. An org whose definition is still being read, or cannot be, is a box that says so; the others are drawn. */
function AllOrgsChart({ me, teams, loading, onChoose }: ChartProps) {
  const { t } = useI18n()
  const api = useApi()
  const definitions = useQueries({ queries: me.orgs.map((org) => orgDefinitionQuery(api, org.id)) })
  const inputs = me.orgs.map((org, index) => ({ org, definition: definitions[index]?.data, failed: definitions[index]?.error != null }))
  const orgs = buildAllOrgsTree(inputs, teams, me.account.id, loading)
  return (
    <>
      <div className="page-head">
        <h1 className="page-title">{t.org.allTitle}</h1>
        <OrgMenu value={ALL_ORGS} orgs={me.orgs} onChoose={onChoose} />
      </div>
      <OrgChartViewer resetKey={`${ALL_ORGS}/${orgs.filter((one) => one.state === 'ready').length}`} fileName="org-chart-all-orgs">
        <AllOrgsTree account={me.account.label} orgs={orgs} />
      </OrgChartViewer>
    </>
  )
}

/** The menu of the chart's organizations, with "all" first when there is more than one. */
function OrgMenu({ value, orgs, onChoose }: { value: string; orgs: ReadonlyArray<{ id: string; label: string }>; onChoose: (org: string) => void }) {
  const { t } = useI18n()
  if (orgs.length < 2) return null
  return (
    <select aria-label={t.org.chooseOrg} value={value} onChange={(event) => onChoose(event.target.value)}>
      <option value={ALL_ORGS}>{t.org.allOrgs}</option>
      {orgs.map((one) => (
        <option key={one.id} value={one.id}>{one.label}</option>
      ))}
    </select>
  )
}

/** One org's chart of its departments and teams, optionally focused on a department: the chart of a node that does not give the people's. Its definition suspends the region; failing for good, it is the region's failure. */
function DepartmentsChart({ me, teams, loading, org, unit, onChoose }: ChartProps & { org: Me['orgs'][number]; unit: string | undefined }) {
  const { t } = useI18n()
  const api = useApi()
  const { data: definition } = useSuspenseQuery(orgDefinitionQuery(api, org.id))
  const tree = buildOrgTree(definition, teams, me.account.id, unit, loading)
  return (
    <>
      <OrgHeading me={me} org={org} onChoose={onChoose} />
      {tree.focus === undefined ? null : (
        <p className="oc-up">
          <Link to="/org" search={{ org: org.id }}>{t.org.whole}</Link>
        </p>
      )}
      {tree.children.length === 0 && tree.focus !== undefined ? (
        <p className="empty">{t.org.emptyDepartment}</p>
      ) : (
        <OrgChartViewer resetKey={`${org.id}/${unit ?? '' /* stand-in-ok(routing): the key that resets the chart's view when the department changes */}`} fileName={`org-chart-${org.id}${unit === undefined ? '' : `-${unit}`}`}>
          <OrgTree tree={tree} org={org.id} orgLabel={org.label} />
        </OrgChartViewer>
      )}
    </>
  )
}

/** The title of one org's chart, and the menu to choose another. */
function OrgHeading({ me, org, onChoose }: { me: Me; org: Me['orgs'][number]; onChoose: (org: string) => void }) {
  const { t } = useI18n()
  return (
    <div className="page-head">
      <h1 className="page-title">{t.org.title(org.label)}</h1>
      <OrgMenu value={org.id} orgs={me.orgs} onChoose={onChoose} />
    </div>
  )
}

type OneOrgProps = ChartProps & { org: Me['orgs'][number]; unit: string | undefined }

/**
 * The chart of an org's people and AI agents, as the node has worked it out, for an org the node says is written in units. Where the node does not give it to this
 * viewer (403 or 404), or says the org is not in units (a shape other than 2, or none), it is the chart of departments and teams, which shows what the runtimes say of
 * each team that such an org's definition does not; any other failure is the region's.
 */
function PeopleChart(props: OneOrgProps) {
  const api = useApi()
  const chart = useQuery(orgChartQuery(api, props.org.id))
  if (chart.isPending) return <OrgChartSkeleton />
  if (chart.error !== null) {
    if (isNotTheOwner(chart.error)) return <DepartmentsChart {...props} />
    throw chart.error
  }
  if (!isInUnits(chart.data)) return <DepartmentsChart {...props} />
  return (
    <>
      <OrgHeading me={props.me} org={props.org} onChoose={props.onChoose} />
      <OrgPeopleChart key={chart.data.org} chart={chart.data} fileName={`org-chart-${props.org.id}`} />
    </>
  )
}

/** The node's capability `orgChart` says it gives the chart of people; a node that does not list it has the chart of departments and teams. (A member the node hosts never gets here: the router does not open the owner's pages for them, so they are asked nothing.) */
function OneOrgChart(props: OneOrgProps) {
  const api = useApi()
  const { data: about } = useSuspenseQuery(aboutQuery(api))
  return about.capabilities.includes('orgChart') ? <PeopleChart {...props} /> : <DepartmentsChart {...props} />
}

/** What each org's own chart says, as the area of that org in the chart of every org: being read, not readable, or here. */
function resultOf(chart: UseQueryResult<OrgChartAnswer>, mineOf: (chart: OrgChart) => Mine): OrgOfAll['result'] {
  if (chart.isPending) return { state: 'loading' }
  return chart.error !== null || chart.data === undefined ? { state: 'failed' } : { state: 'ready', chart: chart.data, mine: mineOf(chart.data) }
}

/**
 * Every org's chart of people and AI agents, each in an area of its own. Where the node gives the viewer none of them (403 or 404 for every org), or says that an org
 * it did read is not in units, it is the chart of departments and teams, as for one org: a chart that drew some orgs one way and the others the other way would show
 * less of the orgs in departments and teams than the chart that is there today.
 */
function AllPeopleCharts(props: ChartProps) {
  const { t } = useI18n()
  const api = useApi()
  const charts = useQueries({ queries: props.me.orgs.map((org) => orgChartQuery(api, org.id)) })
  if (charts.every((chart) => chart.error !== null && isNotTheOwner(chart.error))) return <AllOrgsChart {...props} />
  if (charts.some((chart) => chart.data !== undefined && !isInUnits(chart.data))) return <AllOrgsChart {...props} />
  const orgs = props.me.orgs.flatMap((org, index): OrgOfAll[] => {
    const chart = charts[index]
    return chart === undefined ? [] : [{ id: org.id, label: org.label, result: resultOf(chart, (read) => mineOfOrg(read, props.teams, props.loading)) }]
  })
  return (
    <>
      <div className="page-head">
        <h1 className="page-title">{t.org.allTitle}</h1>
        <OrgMenu value={ALL_ORGS} orgs={props.me.orgs} onChoose={props.onChoose} />
      </div>
      <AllOrgsPeopleChart orgs={orgs} />
    </>
  )
}

/** The node's capability `orgChart` says it gives the chart of people; one that does not list it has the chart of every org as boxes in a tree. */
function AllOrgs(props: ChartProps) {
  const api = useApi()
  const { data: about } = useSuspenseQuery(aboutQuery(api))
  return about.capabilities.includes('orgChart') ? <AllPeopleCharts {...props} /> : <AllOrgsChart {...props} />
}

/** The chart the address names: every org, or one. It reads every team's view, which suspends it until they are read; a team that keeps failing is a box that says so. */
function OrgChart({ org, unit }: OrgChartPageProps) {
  const navigate = useNavigate()
  const { me, teams, loading } = useSuspenseTeamStates()
  const onChoose = (next: string): void => void navigate({ to: '/org', search: { org: next } })
  const selected = me.orgs.find((one) => one.id === org) ?? me.orgs[0]
  if (me.orgs.length > 1 && (org === undefined || org === ALL_ORGS)) return <AllOrgs me={me} teams={teams} loading={loading} onChoose={onChoose} />
  return selected === undefined ? null : <OneOrgChart me={me} teams={teams} loading={loading} org={selected} unit={unit} onChoose={onChoose} />
}

export function OrgChartPage({ org, unit }: OrgChartPageProps) {
  const { t } = useI18n()
  // While another org or department is read, the chart that is shown stays instead of giving way to the skeleton.
  const shownOrg = useDeferredValue(org)
  const shownUnit = useDeferredValue(unit)
  return (
    <Region what={t.loading.what.orgChart} skeleton={<OrgChartSkeleton />}>
      <OrgChart org={shownOrg} unit={shownUnit} />
    </Region>
  )
}
