import { useQueryClient } from '@tanstack/react-query'
import type { ChartMember, OrgChart } from '@/api/clientApi'
import type { PersonState, TeamRequest } from '@/api/teamview'
import { teamKey, type Team } from '@/api/teams'
import { useApi } from '@/api/context'
import { orgChartQuery } from '@/api/lazyQueries/chart'
import { isInUnits } from '@/api/orgChartAnswers'
import { aboutQuery, TEAM_KEY } from '@/api/queries'
import { tasksOnHandOf, type LineageNode } from '@/entities/task/@x/participant'
import { useAgentPlan, type AgentPlanReading } from '@/entities/timeline/@x/participant'
import { awaitedBy, membershipsOf, namesOfAgent, namesOfPerson, placesOf, readAgents, readPersons, type AgentNames } from '@/entities/presence/@x/participant'
import { completeOf } from '@/reading/reading'
import { readAgain } from '@/reading/readAgain'
import { useCapability } from '@/reading/useCapability'
import { isNotTheOwner } from '@/entities/viewer/@x/participant'
import { useReadDetail, type ReadDetail } from '@/reading/useRead'
import { useTeamStates, type OrgStates } from '@/teams/useTeams'
import { memberOf, participantOf, type Named } from './named'

const NO_NAMES: ReadonlyMap<string, string> = new Map()

/** What a card knows of someone so far. What the node does not give to the viewer is left out, and is no failure. */
export interface Card {
  kind: Named['kind']
  /** Nothing where no one says it: never drawn as idle. */
  state: Exclude<PersonState, 'unknown'> | undefined
  /** Who they are in the org, once that is known. */
  member: string | undefined
  /** The org's chart and their place on it. */
  place: { chart: OrgChart; member: ChartMember } | undefined
  /** The requests of theirs that wait for the viewer's own answer. */
  awaited: ReadonlyArray<{ team: Team; request: TeamRequest }>
  /** What an agent plans and does; none for a person, nor for an agent whose teams are not all known, as one of them may hold a plan. */
  plan: AgentPlanReading | undefined
  /** The tasks they have on hand, as a tree; not known before the teams have answered. */
  tasks: readonly LineageNode[] | undefined
  /** The teams that could not be read, by name: what they hold there is not known. */
  unread: readonly string[]
  isLoading: boolean
  /** Asks again for what could not be read; none where nothing failed. */
  retry: (() => void) | undefined
}

/** A read that is made only where the node offers it: whether it is on its way, and whether it failed. A refusal is neither: the part is not there. */
function standingOf<T>({ reading, failure }: ReadDetail<T>, isAsked: boolean) {
  if (!isAsked || isNotTheOwner(failure)) return { value: undefined, isLoading: false, hasFailed: false }
  return { value: completeOf(reading), isLoading: reading.status === 'loading', hasFailed: reading.status === 'unreadable' }
}

const teamIn = (states: OrgStates | undefined, team: string | undefined) => states?.teams.find(({ ref }) => ref.id === team)?.state

/** The one name that is known of someone whom only their team lists, and the node says no member of the org for. */
const namesIn = (team: Team | undefined, participant: string | undefined): AgentNames | undefined =>
  team === undefined || participant === undefined ? undefined : { status: 'known', names: new Map([[teamKey(team), participant]]), unread: [] }

/** What the card of someone shows, read while the card is open and with the reads that the pages have: the teams' views, the org's chart and the record of what an agent plans. */
export function useCard(who: Named): Card {
  const api = useApi()
  const queryClient = useQueryClient()
  const { me, orgs } = useTeamStates()
  const states = orgs.find(({ org }) => org.id === who.org)
  const charts = useCapability('orgChart')
  const hasChart = completeOf(charts) === true
  const chartRead = standingOf(useReadDetail({ ...orgChartQuery(api, who.org), enabled: hasChart }), hasChart)

  const standing = teamIn(states, who.team)
  const team = standing?.status === 'ready' ? standing.team : undefined
  const participant = participantOf(who, team)
  const chart = chartRead.value
  const member = memberOf(who, team, chart?.viewer)
  const onChart = chart === undefined || !isInUnits(chart) ? undefined : chart.members.find((one) => one.id === member)
  const kind = participant?.kind ?? (onChart === undefined ? who.kind : onChart.kind === 'agent' ? 'agent' : 'human')
  const identity = member === undefined ? namesIn(team, participant?.id) : kind === 'agent' ? namesOfAgent(states, member) : namesOfPerson(states, member, chart?.viewer)
  const names = identity?.status === 'known' ? identity.names : NO_NAMES
  const memberships = membershipsOf(states, names)
  const reading = useAgentPlan(kind === 'agent' ? placesOf(names) : [])
  // With no plan in the teams that were read, a team that was not read may hold one: it is not said that there is none.
  const isPlanUnknown = names.size === 0 || (identity?.status === 'known' && identity.unread.length > 0 && reading.status === 'ready' && reading.plans.length === 0)
  const plan = kind !== 'agent' || isPlanUnknown ? undefined : reading
  // Where the screen names no participant, what the teams of the org say of them, as their own page does.
  const theirs = memberships.map(({ team: one }) => one)
  const said = member === undefined ? undefined : (kind === 'agent' ? readAgents(theirs, who.org) : readPersons(theirs, who.org, chart?.viewer)).get(member)?.state
  const state = participant?.state ?? who.state ?? said

  const hasFailed = charts.status === 'unreadable' || chartRead.hasFailed || standing?.status === 'failed'
  return {
    kind,
    state: state === 'unknown' ? undefined : state,
    member,
    place: chart === undefined || onChart === undefined ? undefined : { chart, member: onChart },
    awaited: awaitedBy(memberships),
    plan,
    tasks: identity?.status === 'known' ? tasksOnHandOf(memberships) : undefined,
    unread: identity?.status === 'known' ? identity.unread : [],
    isLoading: me === undefined || standing?.status === 'loading' || charts.status === 'loading' || chartRead.isLoading || identity?.status === 'loading' || plan?.status === 'loading',
    retry: hasFailed
      ? () => {
          for (const { queryKey } of [aboutQuery(api), orgChartQuery(api, who.org)]) void readAgain(queryClient, queryKey)
          if (standing?.status === 'failed') void queryClient.invalidateQueries({ queryKey: [...TEAM_KEY, who.org, who.team] })
        }
      : undefined,
  }
}
