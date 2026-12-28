import { useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'
import { useApi } from '@/api/context'
import { failureText } from '@/api/failure'
import { membersQuery, waitingClaimsQuery } from '@/api/lazyQueries/members'
import { meQuery } from '@/api/queries'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { completeOf, errorOf } from '@/reading/reading'
import { isNotTheOwner } from '@/reading/useOwnerAccess'
import { useRead } from '@/reading/useRead'
import { OrgFilter } from '@/shared/OrgFilter'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { useOrgScope } from '@/shared/useOrgScope'
import { Button } from '@/shared/ui/button'
import { Choice } from '@/shared/ui/choice'
import { ToggleGroup, ToggleGroupItem } from '@/shared/ui/toggle-group'
import { Find } from '../find/Find'
import { AgentsList } from './AgentsList'
import { HeldChanges } from './HeldChanges'
import { PeopleList } from './PeopleList'
import { StandingIcon, STANDINGS, type StandingFilter } from './standing'
import type { MembersAccess } from './useMembersAccess'
import './members.css'
import '@/i18n/areas/members'
import '@/i18n/areas/settingsScreen'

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
}

/** Who takes part in each org shown, for its owner: its people first, and its agents a press away. What is looked for stays when the kind changes. */
export function MembersSection({ access, org }: SectionProps) {
  const { t } = useI18n()
  const text = t.members
  const api = useApi()
  const me = completeOf(useRead(meQuery(api)))
  const scope = useOrgScope(me, 'members', access.status === 'available' ? access.orgs : [], org)
  const [looked, setLooked] = useState<Looked>({ kind: 'people', words: '', filter: 'all' })
  if (access.status === 'loading') return <Loading><Skeleton kind="short" /></Loading>
  if (access.status === 'unknown') return <p className="empty" role="alert">{failureText(t, access.error)}</p>
  if (access.status === 'none') return <p className="empty">{text.unavailable}</p>
  return (
    <>
      <OrgFilter orgs={scope.options} chosen={scope.pressed} label={text.org} onChoose={scope.choose} />
      <Choice<Kind> label={text.kind} options={[{ value: 'people', word: text.members }, { value: 'agents', word: text.agents }]} value={looked.kind} onChange={(kind) => setLooked({ ...looked, kind })} />
      <Find through={text.through} words={looked.words} onWords={(words) => setLooked({ ...looked, words })}>
        {looked.kind === 'people' ? <StandingFilters filter={looked.filter} onFilter={(filter) => setLooked({ ...looked, filter })} /> : null}
      </Find>
      {scope.shown.map((id) => (
        <section key={id} aria-label={scope.shown.length > 1 ? scope.labelOf(id) : undefined}>
          {scope.shown.length > 1 ? (
            <h3 className="mb-org-name">
              <Icon name="org" />
              {scope.labelOf(id)}
            </h3>
          ) : null}
          {/* The people stay behind the agents: a row that was opened stays open. */}
          <div hidden={looked.kind !== 'people'}>
            <PeopleOf org={id} looked={looked} />
          </div>
          {looked.kind === 'agents' ? <AgentsList org={id} words={looked.words} /> : null}
        </section>
      ))}
    </>
  )
}

const FILTERS: readonly StandingFilter[] = ['all', ...STANDINGS]

function StandingFilters({ filter, onFilter }: { filter: StandingFilter; onFilter: (filter: StandingFilter) => void }) {
  const text = useI18n().t.members
  const choose = (pressed: readonly string[]) => {
    const next = FILTERS.find((one) => one === pressed[0])
    if (next !== undefined) onFilter(next)
  }
  return (
    <ToggleGroup className="find-filters" aria-label={text.standing} variant="outline" size="sm" value={[filter]} onValueChange={choose}>
      {FILTERS.map((one) => (
        <ToggleGroupItem key={one} value={one}>
          {one === 'all' ? null : <StandingIcon standing={one} />}
          {one === 'all' ? text.all : text.standings[one]}
        </ToggleGroupItem>
      ))}
    </ToggleGroup>
  )
}

function PeopleOf({ org, looked }: { org: string; looked: Looked }) {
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
        <p className="empty" role="alert">
          {t.members.claims.unread}{' '}
          <Button variant="outline" size="sm" onClick={() => void queries.invalidateQueries({ queryKey: ['claims'] })}>
            {t.settingsScreen.failed.retry}
          </Button>
        </p>
      ) : null}
      {/* A list that has not been read offers no new link, since a new link would end a claim someone may be waiting on. */}
      <PeopleList members={members.value} claims={waiting} words={looked.words} filter={looked.filter} />
      <HeldChanges members={members.value} claims={waiting} />
    </>
  )
}
