import { lazy, Suspense } from 'react'
import type { OrgChart } from '@/api/clientApi'
import { Icon } from '@/icons/Icon'
import { useI18n } from '@/i18n'
import { TalkToOrgAgent } from '@/features/talk-to'
import { SettingsSlot, useSettings } from '../tree/Editable'
import { PlainButton } from '@/shared/ui/plain-button'
import { PageBar } from '../bar/PageBar'
import { PersonHead } from './PersonHead'
import { useTeamStates } from '@/teams/useTeams'
import { headStateOf, isMemberTeamFailed, membershipsOf, namesOfAgent, namesOfPerson, urgentPresence, useAgentStates, usePersonStates } from '@/entities/presence'
import { useTasksAccess } from '../tabs/tasks/useTasksAccess'
import { MemberNow } from './MemberNow'
import { PermissionsPart } from './PermissionsPart'
import { Places } from './Places'
import { WaitingForAnswer } from './WaitingForAnswer'
import { Part } from '@/shared/Part'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { askAgain } from '@/shared/lib/loading'
import './person.css'
import '@/i18n/areas/orgUnits'
import '@/i18n/areas/unitPerson'
import '@/i18n/areas/unitParticipants'
import '@/i18n/areas/unitState'
import '@/i18n/areas/talk'
import '@/i18n/areas/timeline'

interface Props {
  org: string
  chart: OrgChart
  /** The unit the page was opened from, which "back" goes to. */
  unit: string | undefined
  member: string
}

/** The tasks an agent holds are read with the tickets, which only an agent's page needs, so their code is loaded when one is shown. */
const HeldTasks = lazy(() => askAgain(() => import('./HeldTasks')).then((module) => ({ default: module.HeldTasks })))
/** An agent's timeline reads the node and draws its rows, which a person's page never does. */
const PlanPart = lazy(() => askAgain(() => import('./PlanPart')).then((module) => ({ default: module.PlanPart })))

/** The names an agent has in no team: the page of an agent no team names reads no events. */
const NO_NAMES: ReadonlyMap<string, string> = new Map()

/**
 * The page of a person or an agent, opened from the unit tree: what they are doing now (the state the team gives, and the one line of its runtime), their recent
 * activity, and the units they are in. What only an agent has, the state and the events by its runtime name, a person does not get (the node gives no join for
 * a person), and the page says so rather than showing a state it has no way to know.
 */
export function PersonPage({ org, chart, unit, member: id }: Props) {
  const { t } = useI18n()
  const member = chart.members.find((one) => one.id === id)
  const from = chart.units.find((one) => one.id === unit)
  if (member === undefined) {
    return (
      <div className="unit-page">
        <PageBar org={org} back={{ unit: from?.id, label: from?.label ?? t.orgUnits.page.back }} />
        <div className="unit-body">
          <div className="empty">
            <strong>{t.unitPerson.notFound.title}</strong>
            <p className="muted">{t.unitPerson.notFound.text}</p>
          </div>
        </div>
      </div>
    )
  }
  return (
    <div className="unit-page">
      <Member org={org} chart={chart} member={member} via={unit} />
    </div>
  )
}

function AgentEntry({ org, chart, member }: { org: string; chart: OrgChart; member: Member }) {
  const editing = useSettings(org, chart.shape)
  const { t } = useI18n()
  if (!editing) return null
  if (editing.org === org) return <SettingsSlot kind="agent" id={member.id} />
  return (
    <PlainButton look="outline" className="agent-settings-button" onClick={() => editing.choose(org)}>
      <Icon name="settings" /><span>{t.orgUnits.page.settings(member.label)}</span>
    </PlainButton>
  )
}

type Member = OrgChart['members'][number]

function StateLine({ head, isAgent, isStateAwaited }: { head: ReturnType<typeof headStateOf>; isAgent: boolean; isStateAwaited: boolean }) {
  const { t, fmt } = useI18n()
  const kind = isAgent ? t.orgUnits.personHeader.kinds.agent : t.orgUnits.personHeader.kinds.person
  if (head === undefined) {
    return (
      <>
        <span className="sr-only">{kind}</span>
        {isStateAwaited ? <Skeleton kind="short" /> : null}
      </>
    )
  }
  const word = head.word === 'needs-you' || head.word === 'waiting' ? t.unitParticipants.person.states[head.word] : t.talk.states[head.word]
  return (
    <span className="person-state" data-state={head.word}>
      <span className="sr-only">{kind} · </span>
      {`${word}${head.since === undefined ? '' : ` ${t.unitState.agents.since(fmt.clock(head.since))}`}`}
    </span>
  )
}

function Member({ org, chart, member, via }: { org: string; chart: OrgChart; member: Member; via: string | undefined }) {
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
  const said = <StateLine head={head} isAgent={isAgent} isStateAwaited={isStateAwaited} />
  const mark = reading === undefined || reading.state === 'unknown' ? undefined : reading.state
  return (
    <>
      <PersonHead org={org} chart={chart} unit={via} member={member} state={mark} said={said} end={isAgent ? <TalkToOrgAgent org={org} member={member.id} className="person-talk" isNamed /> : null} />
      <div className="unit-body person-body">
        <WaitingForAnswer memberships={memberships} />
        {isAgent ? (
          <Suspense fallback={<PlanLoading />}>
            <PlanPart identity={names} />
          </Suspense>
        ) : null}
        <MemberNow org={org} chart={chart} member={member} reading={reading} isTeamFailed={isTeamFailed} isStateAwaited={isStateAwaited} />
        {(isAgent || member.team !== undefined || reading !== undefined) && access !== 'none' ? (
          <Suspense fallback={<HeldLoading />}>
            <HeldTasks org={org} chart={chart} kind={member.kind} member={member.id} via={via} identity={names} isAccessAwaited={access === 'loading'} />
          </Suspense>
        ) : null}
        <Places org={org} chart={chart} member={member} />
        <PermissionsPart org={org} chart={chart} member={member} />
        {isAgent && <AgentEntry org={org} chart={chart} member={member} />}
      </div>
    </>
  )
}

/** What stands where the timeline is while its code is loaded. */
function PlanLoading() {
  const { t } = useI18n()
  return (
    <Part title={t.timeline.title} icon="timeline">
      <Loading quiet>
        <Skeleton kind="line" />
      </Loading>
    </Part>
  )
}

/** What stands where the tasks held are while their code is loaded: its heading and a bar for the rest. */
function HeldLoading() {
  const { t } = useI18n()
  return (
    <Part title={t.unitPerson.held.title} icon="tasks">
      <Loading quiet>
        <Skeleton kind="line" />
      </Loading>
    </Part>
  )
}
