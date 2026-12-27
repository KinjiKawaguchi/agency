import { Link } from '@tanstack/react-router'
import { lazy, Suspense, useMemo } from 'react'
import type { OrgChart } from '../../api/clientApi'
import type { TaggedEvent } from '../../activity/stream'
import type { Messages } from '../../i18n/en'
import { useI18n } from '../../i18n'
import { useActivityStream } from '../../activity/useActivityStream'
import { Face } from '../../people/Face'
import { TalkToOrgAgent } from '@/features/talk-to'
import { teamsUnder, type UnitTeam } from '../subtree'
import { useTeamStates } from '../../teams/useTeams'
import { useAgentStates, type AgentReading } from '../useAgentStates'
import { usePersonStates } from '../usePersonStates'
import { isMemberTeamFailed, namesOfAgent, namesOfPerson } from './agentNames'
import { permissionItems, type PermissionItem } from './permissions'
import { Line } from '../tabs/state/FlowFeed'
import { useTasksAccess } from '../tabs/tasks/useTasksAccess'
import { headStateOf, membershipsOf, urgentPresence } from './presence'
import { WaitingForAnswer } from './WaitingForAnswer'
import { WaitingOnYou } from './WaitingOnYou'
import { Loading, Skeleton } from '../../shared/Skeleton'
import { useHeldRefs } from './useHeldRefs'
import { RECENT_WINDOW_MS, recentOf } from './recent'
import '../tabs/state/state.css'
import './person.css'
import '../../i18n/areas/orgUnits'
import '../../i18n/areas/unitPerson'
import '../../i18n/areas/unitParticipants'
import '../../i18n/areas/unitState'
import '../../i18n/areas/talk'

interface Props {
  org: string
  chart: OrgChart
  /** The unit the page was opened from, which "back" goes to. */
  unit: string | undefined
  member: string
}

/** The tasks an agent holds are read with the tickets, which only an agent's page needs, so their code is loaded when one is shown. */
const HeldTasks = lazy(() => import('./HeldTasks').then((module) => ({ default: module.HeldTasks })))

/** The names an agent has in no team: the page of an agent no team names reads no events. */
const NO_NAMES: ReadonlyMap<string, string> = new Map()

const unitLink = (org: string, unit: string | undefined) => ({ to: '/org/{-$org}/{-$unit}', params: { org, unit } }) as const

/**
 * The page of a person or an agent, opened from the unit tree: what they are doing now (the state the team gives, and the one line of its runtime), their recent
 * activity, and the units they are in. What only an agent has, the state and the events by its runtime name, a person does not get (the node gives no join for
 * a person), and the page says so rather than showing a state it has no way to know.
 */
export function PersonPage({ org, chart, unit, member: id }: Props) {
  const { t } = useI18n()
  const member = chart.members.find((one) => one.id === id)
  const back = unit === undefined ? undefined : chart.units.find((one) => one.id === unit)
  const backLink = (
    <Link className="unit-back person-back" {...unitLink(org, unit)}>
      {t.unitPerson.back(back?.label ?? t.orgUnits.page.back)}
    </Link>
  )
  if (member === undefined) {
    return (
      <div className="person-page">
        {backLink}
        <div className="empty">
          <strong>{t.unitPerson.notFound.title}</strong>
          <p className="muted">{t.unitPerson.notFound.text}</p>
        </div>
      </div>
    )
  }
  return (
    <div className="person-page">
      {backLink}
      <Member org={org} chart={chart} member={member} via={unit} />
    </div>
  )
}

type Member = OrgChart['members'][number]

function Member({ org, chart, member, via }: { org: string; chart: OrgChart; member: Member; via: string | undefined }) {
  const { t, fmt } = useI18n()
  const text = t.unitPerson
  const isAgent = member.kind === 'agent'
  const access = useTasksAccess({ org })
  const agents = useAgentStates(org)
  const persons = usePersonStates(org, chart.viewer)
  const { readings, isLoading } = isAgent ? agents : persons
  const reading = readings.get(member.id)
  const { orgs } = useTeamStates()
  const states = orgs.find(({ org: ref }) => ref.id === org)
  const names = isAgent ? namesOfAgent(states, member.id) : namesOfPerson(states, member.id, chart.viewer)
  const isTeamFailed = isMemberTeamFailed(states, member.team)
  const memberships = membershipsOf(states, reading?.teamNames ?? NO_NAMES)
  const urgent = urgentPresence(memberships)
  const head = headStateOf(urgent, reading)
  // A person in no team who is not the viewer has no state to wait for: the node gives none for them.
  const isStateAwaited = reading === undefined && isLoading && (isAgent || member.team !== undefined || chart.viewer === member.id)
  return (
    <>
      <header className="person-head">
        <Face label={member.label} kind={isAgent ? 'agent' : 'human'} size="lg" />
        <div className="person-head-text">
          <h2>
            {member.label}
            {isAgent ? <TalkToOrgAgent org={org} member={member.id} className="unit-talk" /> : null}
          </h2>
          <p className="muted">
            {isAgent ? text.kinds.agent : text.kinds.person}
            {head === undefined ? null : ` · ${head.word === 'needs-you' || head.word === 'waiting' ? t.unitParticipants.person.states[head.word] : t.talk.states[head.word]}${head.since === undefined ? '' : ` ${t.unitState.agents.since(fmt.clock(head.since))}`}`}
          </p>
          {isStateAwaited ? <Skeleton kind="short" /> : null}
          {reading === undefined || reading.note === '' ? null : <p className="muted">{reading.note}</p>}
          <WaitingForAnswer memberships={memberships} />
        </div>
      </header>
      <MemberNow org={org} chart={chart} member={member} reading={reading} isTeamFailed={isTeamFailed} isStateAwaited={isStateAwaited} />
      {(isAgent || member.team !== undefined || reading !== undefined) && access !== 'none' ? (
        <Suspense fallback={<HeldLoading />}>
          <HeldTasks org={org} chart={chart} kind={member.kind} member={member.id} via={via} identity={names} isAccessAwaited={access === 'loading'} />
        </Suspense>
      ) : null}
      <Permissions org={org} chart={chart} member={member} />
      <Places org={org} chart={chart} member={member} />
    </>
  )
}

interface NowProps {
  org: string
  chart: OrgChart
  member: Member
  reading: AgentReading | undefined
  isTeamFailed: boolean
  isStateAwaited: boolean
}

/**
 * What a member is doing now: the events their team reports under their name, for an agent and for a person a team names, and what could not be read said as that.
 * The viewer's own page has, before it, what waits for their answer.
 */
function MemberNow({ org, chart, member, reading, isTeamFailed, isStateAwaited }: NowProps) {
  const { t } = useI18n()
  const text = t.unitPerson
  const isAgent = member.kind === 'agent'
  const isViewer = chart.viewer === member.id
  const hasEvents = isAgent || reading !== undefined
  return (
    <>
      {isViewer ? (
        <section className="person-now" aria-label={text.now.waiting.title}>
          <div className="us-head">
            <h3>{text.now.waiting.title}</h3>
          </div>
          <WaitingOnYou org={org} />
        </section>
      ) : null}
      <section className="person-now" aria-label={isViewer ? text.now.titleYou : text.now.title}>
        <div className="us-head">
          <h3>{isViewer ? text.now.titleYou : text.now.title}</h3>
          {hasEvents ? (
            <span className="us-live">
              <i aria-hidden="true" />
              {text.now.live}
            </span>
          ) : null}
        </div>
        {reading === undefined && !isStateAwaited ? <p className="muted">{unknownState(text, isTeamFailed, isAgent)}</p> : null}
        {hasEvents ? <RecentActivity org={org} chart={chart} member={member} reading={reading} /> : null}
      </section>
    </>
  )
}

/** Why a member has no state: their team could not be read, or it does not say (an agent no participant names; a person the node does not name). */
function unknownState(text: Messages['unitPerson'], isTeamFailed: boolean, isAgent: boolean): string {
  if (isTeamFailed) return text.now.teamFailed
  return isAgent ? text.now.unreadable : text.now.human
}

/** The teams of the unit, then the ones of the org that name the member (`org/team`) and are not among them. */
function withNamingTeams(unitTeams: UnitTeam[], chart: OrgChart, naming: readonly string[]): UnitTeam[] {
  const known = new Set(unitTeams.map((team) => `${team.org}/${team.team}`))
  const extra = naming.filter((key) => !known.has(key)).map((key) => ({ org: chart.org, team: key.slice(key.indexOf('/') + 1), label: chart.units.find((unit) => `${chart.org}/${unit.id}` === key)?.label ?? key }))
  return extra.length === 0 ? unitTeams : [...unitTeams, ...extra]
}

/** The events their teams report under the member's name, newest first. */
function RecentActivity({ org, chart, member, reading }: { org: string; chart: OrgChart; member: Member; reading: AgentReading | undefined }) {
  const { t } = useI18n()
  const text = t.unitPerson
  const sitsIn = member.kind === 'agent' ? member.unit : member.team
  // The teams of their unit, and the ones that give them a name, which a person in a unit with no team of its own is read in.
  // The readings are made again at each render, so the memo goes by the keys, which are what changes the teams.
  // stand-in-ok(optional): a member no team names has no names, and then only the teams of their unit are read
  const namingKeys = [...(reading?.teamNames.keys() ?? [])].toSorted().join(' ')
  const teams = useMemo(() => withNamingTeams(sitsIn === undefined ? [] : teamsUnder(chart, sitsIn), chart, namingKeys === '' ? [] : namingKeys.split(' ')), [chart, sitsIn, namingKeys])
  const stream = useActivityStream(teams, RECENT_WINDOW_MS)
  const labels = useMemo(() => new Map(teams.map((team) => [`${team.org}/${team.team}`, team.label])), [teams])
  const nameIn = reading?.teamNames ?? NO_NAMES
  const held = useHeldRefs(org, nameIn)
  const recent = recentOf(stream.events, nameIn, held.refs, Date.now())
  // Only a read that failed is one that could not be read: a team whose node answers that it reports no activity (`unreported`) is not that.
  const unread = stream.failing.map((key) => labels.get(key) ?? key)
  return (
    <div className="us-col">
      <div className="us-h">{text.recent.title}</div>
      <Recent recent={recent} labels={labels} unread={unread} isReading={stream.pending.length > 0 || held.isReading} hasTeams={teams.length > 0} hasUnreported={stream.unreported.length > 0} />
    </div>
  )
}

/** The permissions of a member as short items: what they decide, sign and read. A person's role and what they read wait for the node to say their role. */
function Permissions({ org, chart, member }: { org: string; chart: OrgChart; member: Member }) {
  const { t } = useI18n()
  const text = t.unitPerson.permissions
  const { orgs } = useTeamStates()
  const isRootNode = orgs.find(({ org: ref }) => ref.id === org)?.org.isRoot === true
  const items = permissionItems({ kind: member.kind, isViewer: chart.viewer === member.id, isRootNode })
  const value: Record<PermissionItem, string> = {
    decides: member.kind === 'agent' ? text.none : text.addressedToThem,
    signs: text.holdsNoKey,
    reads: text.ownTeam,
    orgChanges: text.rootKeyHere,
  }
  return (
    <section className="person-permissions" aria-label={text.title}>
      <div className="us-h">{text.title}</div>
      <ul>
        {items.map((item) => (
          <li key={item}>{text.line(text[item], value[item])}</li>
        ))}
      </ul>
    </section>
  )
}

interface RecentProps {
  recent: readonly TaggedEvent[]
  labels: ReadonlyMap<string, string>
  unread: readonly string[]
  isReading: boolean
  hasTeams: boolean
  /** A team's node answers that it reports no activity: with nothing listed, "nothing happened" is not known. */
  hasUnreported: boolean
}

function Recent({ recent, labels, unread, isReading, hasTeams, hasUnreported }: RecentProps) {
  const { t, fmt } = useI18n()
  if (!hasTeams) return <p className="muted">{t.unitPerson.recent.noTeam}</p>
  if (recent.length === 0 && isReading) {
    return (
      <Loading quiet>
        <Skeleton kind="box" />
      </Loading>
    )
  }
  return (
    <>
      {recent.length === 0 ? (
        unread.length === 0 && !hasUnreported ? <p className="muted">{t.unitPerson.recent.empty}</p> : null
      ) : (
        <ol className="us-feed">
          {recent.map(({ org: eventOrg, team, event }) => (
            <li key={`${eventOrg}/${team}/${event.id}`} className="us-row">
              <time className="muted us-time" dateTime={event.at}>
                {fmt.clock(event.at)}
              </time>
              <div className="us-body">
                {labels.size > 1 ? <span className="us-tag">{labels.get(`${eventOrg}/${team}`) ?? team}</span> : null}
                <Line event={event} />
              </div>
            </li>
          ))}
        </ol>
      )}
      {unread.length === 0 ? null : <p className="muted us-note">{t.unitPerson.recent.unread(unread)}</p>}
    </>
  )
}

function Places({ org, chart, member }: { org: string; chart: OrgChart; member: Member }) {
  const { t } = useI18n()
  const text = t.unitPerson
  const places = chart.units.filter((one) => one.id === member.unit || member.heads.includes(one.id))
  if (places.length === 0) return null
  return (
    <section className="person-where">
      <div className="us-h">{text.where.title}</div>
      {places.map((place) => {
        const isMain = place.id === member.unit
        const tags = [places.length > 1 ? (isMain ? text.where.main : text.where.also) : '', place.head === member.id ? text.where.head : ''].filter((tag) => tag !== '')
        return (
          <div key={place.id} className="person-place">
            <Link {...unitLink(org, place.id)}>
              {place.label}
            </Link>
            <span className="muted">{tags.join(' · ')}</span>
          </div>
        )
      })}
    </section>
  )
}

/** What stands where the tasks held are while their code is loaded: the heading's words and a bar for the rest. */
function HeldLoading() {
  const { t } = useI18n()
  return (
    <section className="person-held" aria-label={t.unitPerson.held.title}>
      <Loading quiet>
        <div className="us-h">{t.unitPerson.held.title}</div>
        <Skeleton kind="line" />
      </Loading>
    </section>
  )
}
