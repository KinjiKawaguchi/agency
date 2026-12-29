import { useQueryClient } from '@tanstack/react-query'
import type { ChartMember, OrgChart } from '@/api/clientApi'
import type { PersonState, TeamRequest } from '@/api/teamview'
import type { Team } from '@/api/teams'
import { useApi } from '@/api/context'
import { orgChartQuery } from '@/api/lazyQueries/chart'
import { ticketsQuery } from '@/api/lazyQueries/tickets'
import { isInUnits } from '@/api/orgChartAnswers'
import { aboutQuery, TEAM_KEY } from '@/api/queries'
import { heldBy, type Held } from '@/entities/task/@x/participant'
import { awaitedBy, membershipsOf, namesOfAgent, namesOfPerson, readAgents, readPersons } from '@/entities/presence/@x/participant'
import { guestOf } from '@/guest/provisional'
import { completeOf } from '@/reading/reading'
import { readAgain } from '@/reading/readAgain'
import { useCapability } from '@/reading/useCapability'
import { isNotTheOwner } from '@/reading/useOwnerAccess'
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
  held: Held | undefined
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

/** What the card of someone shows, read while the card is open and with the reads that the pages have: the teams' views, the org's chart and the owner's tasks. */
export function useCard(who: Named): Card {
  const api = useApi()
  const queryClient = useQueryClient()
  const { me, orgs } = useTeamStates()
  const states = orgs.find(({ org }) => org.id === who.org)
  const isMember = me !== undefined && guestOf(me) === undefined
  const charts = useCapability('orgChart')
  const tickets = useCapability('tickets')
  const hasChart = completeOf(charts) === true
  const hasTickets = completeOf(tickets) === true && isMember
  const chartRead = standingOf(useReadDetail({ ...orgChartQuery(api, who.org), enabled: hasChart }), hasChart)
  const ticketsRead = standingOf(useReadDetail({ ...ticketsQuery(api, who.org), enabled: hasTickets }), hasTickets)

  const standing = teamIn(states, who.team)
  const team = standing?.status === 'ready' ? standing.team : undefined
  const participant = participantOf(who, team)
  const chart = chartRead.value
  const member = memberOf(who, team, chart?.viewer)
  const onChart = chart === undefined || !isInUnits(chart) ? undefined : chart.members.find((one) => one.id === member)
  const kind = participant?.kind ?? (onChart === undefined ? who.kind : onChart.kind === 'agent' ? 'agent' : 'human')
  const identity = member === undefined ? undefined : kind === 'agent' ? namesOfAgent(states, member) : namesOfPerson(states, member, chart?.viewer)
  const names = identity?.status === 'known' ? identity.names : NO_NAMES
  const held = ticketsRead.value === undefined || identity?.status !== 'known' ? undefined : heldBy(ticketsRead.value, names)
  const memberships = membershipsOf(states, names)
  // Where the screen names no participant, what the teams of the org say of them, as their own page does.
  const theirs = memberships.map(({ team: one }) => one)
  const said = member === undefined ? undefined : (kind === 'agent' ? readAgents(theirs, who.org) : readPersons(theirs, who.org, chart?.viewer)).get(member)?.state
  const state = participant?.state ?? who.state ?? said
  const labelOf = (id: string): string => states?.teams.find(({ ref }) => ref.id === id)?.ref.label ?? id

  const hasFailed = [charts, tickets].some(({ status }) => status === 'unreadable') || chartRead.hasFailed || ticketsRead.hasFailed || standing?.status === 'failed'
  return {
    kind,
    state: state === 'unknown' ? undefined : state,
    member,
    place: chart === undefined || onChart === undefined ? undefined : { chart, member: onChart },
    awaited: awaitedBy(memberships),
    held,
    unread: held === undefined || identity?.status !== 'known' ? [] : [...new Set([...held.unread.map(labelOf), ...identity.unread])],
    isLoading: me === undefined || standing?.status === 'loading' || [charts, tickets].some(({ status }) => status === 'loading') || chartRead.isLoading || ticketsRead.isLoading || (hasTickets && identity?.status === 'loading'),
    retry: hasFailed
      ? () => {
          for (const { queryKey } of [aboutQuery(api), orgChartQuery(api, who.org), ticketsQuery(api, who.org)]) void readAgain(queryClient, queryKey)
          if (standing?.status === 'failed') void queryClient.invalidateQueries({ queryKey: [...TEAM_KEY, who.org, who.team] })
        }
      : undefined,
  }
}
