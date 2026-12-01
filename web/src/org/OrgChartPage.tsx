import { useQuery, useQueries, useSuspenseQuery, type UseQueryResult } from '@tanstack/react-query'
import { Link, useNavigate } from '@tanstack/react-router'
import { useDeferredValue, useMemo } from 'react'
import { useApi } from '../api/context'
import type { Me, OrgChart } from '../api/clientApi'
import { aboutQuery, orgChartQuery, orgDefinitionQuery, useSuspenseTeamStates } from '../api/queries'
import { isInUnits } from '../api/orgChartAnswers'
import type { Team } from '../api/teams'
import { isNotTheOwner } from '../history/useHistoryAccess'
import { useI18n } from '../i18n'
import { AllOrgsPeopleChart, type OrgOfAll } from '../orgchart/AllOrgsPeopleChart'
import { mineOfOrg } from '../orgchart/mine'
import type { Mine } from './tree'
import { OrgPeopleChart } from '../orgchart/OrgPeopleChart'
import { ChartCrumbs } from '../orgchart/ChartCrumbs'
import { crumbsOf, type Step } from '../orgchart/crumbs'
import { searchFor, type ChartFocus } from '../orgchart/focus'
import { Region } from '../shared/Region'
import { OrgChartSkeleton } from './OrgChartSkeleton'
import { OrgChartViewer } from './OrgChartViewer'
import { AllOrgsTree, OrgTree } from './OrgTree'
import { buildAllOrgsTree, buildOrgTree } from './tree'
import './org.css'
import '../i18n/areas/org'
import '../i18n/areas/chart'

/** The value of the organization menu that draws every org in one chart. */
export const ALL_ORGS = 'all'

interface OrgChartPageProps {
  /** The organization to draw, or `all` for every one; every one when the viewer belongs to several and none is named, else their only one. */
  org: string | undefined
  /** The node of the org that the chart is rooted at: a department or a unit, or a team; the org itself when none. */
  unit: string | undefined
  team: string | undefined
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

/** One org's departments and teams as the old chart draws them, for its area in the chart of every org: its definition suspends the region, as the chart of one org does. */
function OlderOrgBody({ me, teams, loading, org, orgLabel }: { me: Me; teams: readonly Team[]; loading: ReadonlySet<string>; org: string; orgLabel: string }) {
  const api = useApi()
  const { data: definition } = useSuspenseQuery(orgDefinitionQuery(api, org))
  return <OrgTree tree={buildOrgTree(definition, teams, me.account.id, {}, loading)} org={org} orgLabel={orgLabel} />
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

/** One org's chart of its departments and teams, rooted at the org or at a department or a team of it: the chart of a node that does not give the people's. Its definition suspends the region; failing for good, it is the region's failure. */
function DepartmentsChart({ me, teams, loading, org, focus, onChoose }: ChartProps & { org: Me['orgs'][number]; focus: ChartFocus }) {
  const { t } = useI18n()
  const api = useApi()
  const { data: definition } = useSuspenseQuery(orgDefinitionQuery(api, org.id))
  const tree = buildOrgTree(definition, teams, me.account.id, focus, loading)
  const steps = tree.path.map((step) => ({ label: step.label, focus: step.kind === 'team' ? { team: step.id } : { unit: step.id } }))
  const crumbs = crumbsOf({ hasSeveralOrgs: me.orgs.length > 1, everyOrgLabel: t.org.allOrgs, org, steps })
  const focused = tree.path.at(-1)
  return (
    <>
      <OrgHeading me={me} org={org} onChoose={onChoose} {...(focused === undefined ? {} : { title: focused.label })} />
      <ChartCrumbs crumbs={crumbs} />
      {tree.isMissing ? (
        <p className="empty">{t.chart.noSuchFocus} <Link to="/org" search={searchFor(org.id)}>{t.org.whole}</Link></p>
      ) : tree.children.length === 0 && tree.focus !== undefined && tree.focus.kind === 'department' ? (
        <p className="empty">{t.org.emptyDepartment}</p>
      ) : (
        <OrgChartViewer resetKey={`${org.id}/${focus.unit ?? '' /* stand-in-ok(routing): the key that resets the chart's view when the focus changes */}/${focus.team ?? '' /* stand-in-ok(routing): the same */}`} fileName={`org-chart-${org.id}${focused === undefined ? '' : `-${focused.id}`}`}>
          <OrgTree tree={tree} org={org.id} orgLabel={org.label} />
        </OrgChartViewer>
      )}
    </>
  )
}

/** The title of one org's chart, and the menu to choose another. */
function OrgHeading({ me, org, onChoose, title }: { me: Me; org: Me['orgs'][number]; onChoose: (org: string) => void; title?: string }) {
  const { t } = useI18n()
  return (
    <div className="page-head">
      <h1 className="page-title">{title ?? t.org.title(org.label)}</h1>
      <OrgMenu value={org.id} orgs={me.orgs} onChoose={onChoose} />
    </div>
  )
}

type OneOrgProps = ChartProps & { org: Me['orgs'][number]; focus: ChartFocus }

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
  return <PeopleChartFocused {...props} chart={chart.data} />
}

/** The chart of people rooted at the org or at one of its units (a team is a unit there), with the way back up. A unit the org does not have is said, with the way to the org. */
function PeopleChartFocused({ chart, ...props }: OneOrgProps & { chart: OrgChart }) {
  const { t } = useI18n()
  const target = props.focus.unit ?? props.focus.team
  const units = new Map(chart.units.map((unit) => [unit.id, unit]))
  const wanted = target === undefined ? undefined : units.get(target)
  const steps: Step[] = []
  for (let at = wanted; at !== undefined && steps.length <= units.size; at = at.parent === undefined ? undefined : units.get(at.parent)) steps.unshift({ label: at.label, focus: { unit: at.id } })
  const crumbs = crumbsOf({ hasSeveralOrgs: props.me.orgs.length > 1, everyOrgLabel: t.org.allOrgs, org: props.org, steps })
  const isMissing = target !== undefined && wanted === undefined
  return (
    <>
      <OrgHeading me={props.me} org={props.org} onChoose={props.onChoose} {...(wanted === undefined ? {} : { title: wanted.label })} />
      <ChartCrumbs crumbs={crumbs} />
      {isMissing ? <p className="empty">{t.chart.noSuchFocus} <Link to="/org" search={searchFor(props.org.id)}>{t.org.whole}</Link></p> : <OrgPeopleChart key={chart.org} chart={chart} fileName={`org-chart-${props.org.id}${wanted === undefined ? '' : `-${wanted.id}`}`} focus={wanted?.id} />}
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
function resultOf(chart: UseQueryResult<OrgChart>, mineOf: (chart: OrgChart) => Mine): OrgOfAll['result'] {
  if (chart.isPending) return { state: 'loading' }
  // Not given to this viewer (403 or 404), or not in units: the org is drawn as the chart of its departments and teams, whatever shape the others are in.
  if (chart.error !== null) return isNotTheOwner(chart.error) ? { state: 'older' } : { state: 'failed' }
  if (chart.data === undefined) return { state: 'failed' }
  return isInUnits(chart.data) ? { state: 'ready', chart: chart.data, mine: mineOf(chart.data) } : { state: 'older' }
}

/**
 * Every org's chart, each in an area of its own, drawn as that org's shape asks: the chart of people for an org written in units, and the chart of its departments and teams
 * for one that is not (a shape other than 2) or whose chart of people the node does not give the viewer (403 or 404). Drawing them all the older way because one of them is
 * not in units would lose what the others say (a team that holds teams is drawn beside its department there, since the older shape has no team in a team). Where none of them is
 * drawn as a chart of people, it is the chart of every org of departments and teams, as for a node that gives none.
 */
function AllPeopleCharts(props: ChartProps) {
  const { t } = useI18n()
  const api = useApi()
  const charts = useQueries({ queries: props.me.orgs.map((org) => orgChartQuery(api, org.id)) })
  const orgs = props.me.orgs.flatMap((org, index): OrgOfAll[] => {
    const chart = charts[index]
    return chart === undefined ? [] : [{ id: org.id, label: org.label, result: resultOf(chart, (read) => mineOfOrg(read, props.teams, props.loading)) }]
  })
  // None of them is drawn as a chart of people: it is the chart of every org of departments and teams, as for a node that gives no chart of people.
  if (orgs.every((org) => org.result.state === 'older')) return <AllOrgsChart {...props} />
  return (
    <>
      <div className="page-head">
        <h1 className="page-title">{t.org.allTitle}</h1>
        <OrgMenu value={ALL_ORGS} orgs={props.me.orgs} onChoose={props.onChoose} />
      </div>
      <AllOrgsPeopleChart orgs={orgs} older={(org) => <OlderOrgBody me={props.me} teams={props.teams} loading={props.loading} org={org.id} orgLabel={org.label} />} />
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
function OrgChart({ org, unit, team }: OrgChartPageProps) {
  const focus = useMemo((): ChartFocus => ({ ...(unit === undefined ? {} : { unit }), ...(team === undefined ? {} : { team }) }), [unit, team])
  const navigate = useNavigate()
  const { me, teams, loading } = useSuspenseTeamStates()
  const onChoose = (next: string): void => void navigate({ to: '/org', search: { org: next } })
  const selected = me.orgs.find((one) => one.id === org) ?? me.orgs[0]
  if (me.orgs.length > 1 && (org === undefined || org === ALL_ORGS)) return <AllOrgs me={me} teams={teams} loading={loading} onChoose={onChoose} />
  return selected === undefined ? null : <OneOrgChart me={me} teams={teams} loading={loading} org={selected} focus={focus} onChoose={onChoose} />
}

export function OrgChartPage({ org, unit, team }: OrgChartPageProps) {
  const { t } = useI18n()
  // While another org or department is read, the chart that is shown stays instead of giving way to the skeleton.
  const shownOrg = useDeferredValue(org)
  const shownUnit = useDeferredValue(unit)
  const shownTeam = useDeferredValue(team)
  return (
    <Region what={t.loading.what.orgChart} skeleton={<OrgChartSkeleton />}>
      <OrgChart org={shownOrg} unit={shownUnit} team={shownTeam} />
    </Region>
  )
}
