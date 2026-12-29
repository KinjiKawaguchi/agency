import { useMemo } from 'react'
import type { OrgChart } from '@/api/clientApi'
import type { TaggedEvent } from '@/activity/stream'
import { useActivityStream } from '@/activity/useActivityStream'
import { useI18n } from '@/i18n'
import type { Messages } from '@/i18n/en'
import { Nothing, Part } from '@/shared/Part'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { teamsUnder, type UnitTeam } from '../../model/subtree'
import type { AgentReading } from '@/entities/presence'
import { EventLine } from './EventLine'
import { RECENT_WINDOW_MS, recentOf } from './recent'
import { useHeldRefs } from './useHeldRefs'
import { WaitingOnYou } from './WaitingOnYou'
import './person.css'
import '@/i18n/areas/unitPerson'

type Member = OrgChart['members'][number]

/** The names a member has in no team: the page of one no team names reads no events. */
const NO_NAMES: ReadonlyMap<string, string> = new Map()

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
export function MemberNow({ org, chart, member, reading, isTeamFailed, isStateAwaited }: NowProps) {
  const { t } = useI18n()
  const text = t.unitPerson
  const isAgent = member.kind === 'agent'
  const isViewer = chart.viewer === member.id
  const hasEvents = isAgent || reading !== undefined
  return (
    <>
      {isViewer ? (
        <Part title={text.now.waiting.title} icon="inbox">
          <WaitingOnYou org={org} />
        </Part>
      ) : null}
      <Part title={isViewer ? text.now.titleYou : text.now.title} icon="activity" className="person-now" end={hasEvents ? <Live /> : undefined}>
        {reading === undefined || reading.note === '' ? null : <p className="muted">{reading.note}</p>}
        {reading === undefined && !isStateAwaited ? <Nothing icon={isAgent ? 'agent' : 'person'}>{unknownState(text, isTeamFailed, isAgent)}</Nothing> : null}
        {hasEvents ? <RecentActivity org={org} chart={chart} member={member} reading={reading} /> : null}
      </Part>
    </>
  )
}

/** The mark that what the part tells comes in by itself. */
function Live() {
  const { t } = useI18n()
  return (
    <span className="person-live">
      <i aria-hidden="true" />
      {t.unitPerson.now.live}
    </span>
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
    <div className="person-recent">
      <h4 className="person-sub">{text.recent.title}</h4>
      <Recent recent={recent} labels={labels} unread={unread} isReading={stream.pending.length > 0 || held.isReading} hasTeams={teams.length > 0} hasUnreported={stream.unreported.length > 0} />
    </div>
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
  if (!hasTeams) return <Nothing icon="activity">{t.unitPerson.recent.noTeam}</Nothing>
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
        unread.length === 0 && !hasUnreported ? <Nothing icon="activity">{t.unitPerson.recent.empty}</Nothing> : null
      ) : (
        <ol className="person-feed">
          {recent.map(({ org: eventOrg, team, event }) => (
            <li key={`${eventOrg}/${team}/${event.id}`} className="person-event">
              <time className="muted person-event-time" dateTime={event.at}>
                {fmt.clock(event.at)}
              </time>
              <div className="person-event-body">
                {labels.size > 1 ? <span className="person-event-team">{labels.get(`${eventOrg}/${team}`) ?? team}</span> : null}
                <EventLine event={event} />
              </div>
            </li>
          ))}
        </ol>
      )}
      {unread.length === 0 ? null : <p className="muted person-unread">{t.unitPerson.recent.unread(unread)}</p>}
    </>
  )
}
