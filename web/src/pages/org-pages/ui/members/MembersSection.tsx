import { useQueryClient } from '@tanstack/react-query'
import { useCallback, useState } from 'react'
import { useApi } from '@/api/context'
import { failureText } from '@/api/failure'
import { orgChartQuery } from '@/api/lazyQueries/chart'
import { membersQuery, waitingClaimsQuery } from '@/api/lazyQueries/members'
import { meQuery } from '@/api/queries'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { StateMark } from '@/icons/StateMark'
import { completeOf, errorOf } from '@/reading/reading'
import { isNotTheOwner } from '@/reading/useOwnerAccess'
import { useRead } from '@/reading/useRead'
import { useReadParts } from '@/reading/useReadParts'
import { OrgFilter } from '@/shared/OrgFilter'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { useOrgScope } from '@/shared/useOrgScope'
import { AlertMark } from '@/shared/ui/alert-mark'
import { Button } from '@/shared/ui/button'
import { Choice } from '@/shared/ui/choice'
import { useTeams } from '@/teams/useTeams'
import { Filters } from '../find/Filters'
import { Find } from '../find/Find'
import { AgentsList } from './AgentsList'
import { statesIn, type AgentFilter, type AgentState } from './agentStates'
import { lazyPage } from '@/shared/lib/lazyPage'
import type { KeepOrg } from './PartyRow'
import { PeopleList } from './PeopleList'
import { StandingIcon, standingsIn, type Standing, type StandingFilter } from './standing'
import type { MembersAccess } from './useMembersAccess'
import './members.css'
import '@/i18n/areas/members'
import '@/i18n/areas/settingsScreen'

const HeldChanges = lazyPage(() => import('./HeldChanges').then(({ HeldChanges }) => ({ default: HeldChanges })), () => <Loading quiet><Skeleton kind="short" /></Loading>)

interface SectionProps {
  /** What the owner's read of the org's members has shown so far: the page reads it, for its row in the menu and for this. */
  access: MembersAccess
  /** The org the address names: shown alone until an org is chosen in the filter. Every org the owner can read is shown when absent or unknown, or the orgs chosen on this screen. */
  org: string | undefined
}

type Kind = 'people' | 'agents'
/** What the viewer looks for, over every org shown. */
interface Looked {
  kind: Kind
  words: string
  filter: StandingFilter
  /** The one for the agents. */
  state: AgentFilter
}

/** The orgs with an invitation open in a row, one entry for each: they stay on the page while the filter leaves them out, since the link in such a row is shown only once. */
function useKeptOrgs(): { kept: readonly string[]; keep: KeepOrg } {
  // stand-in-ok(device): no form is open when the page opens
  const [kept, setKept] = useState<readonly string[]>([])
  const keep = useCallback((org: string) => {
    setKept((now) => [...now, org])
    return () => setKept((now) => now.filter((_, at) => at !== now.indexOf(org)))
  }, [])
  return { kept, keep }
}

/** Who takes part in each org shown, for its owner: its people first, and its agents a press away. What is looked for stays when the kind changes. */
export function MembersSection({ access, org }: SectionProps) {
  const { t } = useI18n()
  const text = t.members
  const api = useApi()
  const me = completeOf(useRead(meQuery(api)))
  const scope = useOrgScope(me, 'members', access.status === 'available' ? access.orgs : [], org)
  const [asked, setAsked] = useState<Looked>({ kind: 'people', words: '', filter: 'all', state: 'all' })
  const standings = standingsIn(useReadParts(scope.shown.map((id) => membersQuery(api, id))).flatMap(({ reading }) => completeOf(reading) ?? [] /* stand-in-ok(optional): an org that is not read has no one to filter yet */))
  // The charts are asked for once the agents are looked at.
  const charts = useReadParts((asked.kind === 'agents' ? scope.shown : []).map((id) => orgChartQuery(api, id)))
  const states = statesIn(charts.flatMap(({ reading }) => completeOf(reading) ?? [] /* stand-in-ok(optional): an org whose chart is not read has no agent to filter yet */), useTeams().teams)
  // A filter that nobody fits any more is not offered, and everyone is listed until somebody fits it again.
  const looked: Looked = { ...asked, filter: standings.some((one) => one === asked.filter) ? asked.filter : 'all', state: states.some((one) => one === asked.state) ? asked.state : 'all' }
  const { kept, keep } = useKeptOrgs()
  if (access.status === 'loading') return <Loading><Skeleton kind="short" /></Loading>
  if (access.status === 'unknown') return <p className="empty" role="alert">{failureText(t, access.error)}</p>
  if (access.status === 'none') return <p className="empty">{text.unavailable}</p>
  const drawn = scope.options.filter(({ id }) => scope.shown.includes(id) || kept.includes(id))
  return (
    <div className="org-list">
      <OrgFilter orgs={scope.options} chosen={scope.pressed} label={text.org} onChoose={scope.choose} />
      <div className="mb-kinds">
        <Choice<Kind> label={text.kind} options={[{ value: 'people', word: text.members }, { value: 'agents', word: text.agents }]} value={looked.kind} onChange={(kind) => setAsked({ ...asked, kind })} />
      </div>
      <Find through={text.through} words={looked.words} onWords={(words) => setAsked({ ...asked, words })}>
        {looked.kind === 'people' ? <StandingFilters offered={standings} filter={looked.filter} onFilter={(filter) => setAsked({ ...asked, filter })} /> : states.length === 0 ? null : <StateFilters offered={states} filter={looked.state} onFilter={(state) => setAsked({ ...asked, state })} />}
      </Find>
      {drawn.map(({ id }) => (
        <section key={id} hidden={!scope.shown.includes(id)} aria-label={scope.shown.length > 1 ? scope.labelOf(id) : undefined}>
          {scope.shown.length > 1 ? (
            <h3 className="mb-org-name">
              <Icon name="org" />
              {scope.labelOf(id)}
            </h3>
          ) : null}
          {/* The people stay behind the agents: a link just made in a row is not lost. */}
          <div hidden={looked.kind !== 'people'}>
            <PeopleOf org={id} orgLabel={scope.labelOf(id)} looked={looked} onKeep={keep} />
          </div>
          {looked.kind === 'agents' && scope.shown.includes(id) ? <AgentsList org={id} words={looked.words} filter={looked.state} /> : null}
        </section>
      ))}
    </div>
  )
}

interface FiltersProps<One extends string> {
  /** Those that somebody fits. */
  offered: readonly One[]
  filter: One | 'all'
  onFilter: (filter: One | 'all') => void
}

function StandingFilters({ offered, filter, onFilter }: FiltersProps<Standing>) {
  const text = useI18n().t.members
  const filters = offered.map((one) => ({ value: one, word: text.standings[one], icon: <StandingIcon standing={one} /> }))
  return <Filters<StandingFilter> label={text.standing} filters={[{ value: 'all', word: text.all }, ...filters]} filter={filter} onFilter={onFilter} />
}

function StateFilters({ offered, filter, onFilter }: FiltersProps<AgentState>) {
  const { members: text, icons } = useI18n().t
  const mark = (state: AgentState) => (
    <span className="mb-state" aria-hidden="true">
      <StateMark kind={state} />
    </span>
  )
  const filters = offered.map((one) => ({ value: one, word: icons.states[one], icon: mark(one) }))
  return <Filters<AgentFilter> label={text.state} filters={[{ value: 'all', word: text.all }, ...filters]} filter={filter} onFilter={onFilter} />
}

function PeopleOf({ org, orgLabel, looked, onKeep }: { org: string; orgLabel: string; looked: Looked; onKeep: KeepOrg }) {
  const { t } = useI18n()
  const api = useApi()
  const members = useRead(membersQuery(api, org))
  const claims = useRead(waitingClaimsQuery(api))
  const queries = useQueryClient()
  const waiting = completeOf(claims)?.claims.filter((claim) => claim.org === org)
  if (members.status === 'unreadable') return <p className="empty" role="alert">{failureText(t, errorOf(members.failures))}</p>
  if (members.status !== 'complete') return <Loading quiet><Skeleton kind="short" /></Loading>
  // A node with no list of claims (403, 404) has none to show and nothing to say.
  const isUnread = claims.status === 'unreadable' && !isNotTheOwner(errorOf(claims.failures))
  return (
    <>
      {isUnread ? (
        <p className="mb-unread" role="alert">
          <span className="mb-wrong">
            <AlertMark />
            {t.members.claims.unread}
          </span>
          <Button variant="outline" size="sm" onClick={() => void queries.invalidateQueries({ queryKey: ['claims'] })}>
            {t.settingsScreen.failed.retry}
          </Button>
        </p>
      ) : null}
      {/* A list that has not been read offers no new link, since a new link would end a claim someone may be waiting on. */}
      <PeopleList members={members.value} claims={waiting} words={looked.words} filter={looked.filter} onKeep={onKeep} />
      {members.value.held?.length ? <HeldChanges members={members.value} orgLabel={orgLabel} claims={waiting} /> : null}
    </>
  )
}
