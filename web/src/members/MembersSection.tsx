import { useQueryClient } from '@tanstack/react-query'
import { useApi } from '../api/context'
import { failureText } from '../api/failure'
import { meQuery } from '../api/queries'
import { membersQuery, waitingClaimsQuery } from '../api/lazyQueries/members'
import { useI18n } from '../i18n'
import { completeOf, errorOf } from '../reading/reading'
import { isNotTheOwner } from '../reading/useOwnerAccess'
import { useRead } from '../reading/useRead'
import { OrgFilter } from '../shared/OrgFilter'
import { Loading, Skeleton } from '../shared/Skeleton'
import { useOrgScope } from '../shared/useOrgScope'
import { OrgMembersView } from './OrgMembersView'
import { useReadPeopleWhenGone } from './useClaimAnswers'
import type { MembersAccess } from './useMembersAccess'
import './members.css'
import '../i18n/areas/members'
import '../i18n/areas/settingsScreen'

interface SectionProps {
  /** What the owner's read of the org's members has shown so far: the page reads it, for its row in the menu and for this. */
  access: MembersAccess
  /** The org the address names: shown alone until an org is chosen in the filter. Every org the owner can read is shown when absent or unknown, or the orgs chosen on this screen. */
  org: string | undefined
}

/** What the node says of the people of each org shown, for their owner: members and their devices, open seats, external parties, and what waits for the root key. The settings row names it. */
export function MembersSection({ access, org }: SectionProps) {
  const { t } = useI18n()
  const api = useApi()
  const me = completeOf(useRead(meQuery(api)))
  const scope = useOrgScope(me, 'members', access.status === 'available' ? access.orgs : [], org)
  if (access.status === 'loading') return <Loading><Skeleton kind="short" /></Loading>
  if (access.status === 'unknown') return <p className="empty" role="alert">{failureText(t, access.error)}</p>
  if (access.status === 'none') return <p className="empty">{t.members.unavailable}</p>
  return (
    <>
      <OrgFilter orgs={scope.options} chosen={scope.pressed} label={t.members.org} onChoose={scope.choose} />
      {scope.shown.map((id) => (
        <section key={id} aria-label={scope.shown.length > 1 ? scope.labelOf(id) : undefined}>
          {scope.shown.length > 1 ? <h3 className="mb-org-name">{scope.labelOf(id)}</h3> : null}
          <OrgMembersFor org={id} />
        </section>
      ))}
    </>
  )
}

function OrgMembersFor({ org }: { org: string }) {
  const { t } = useI18n()
  const api = useApi()
  const members = useRead(membersQuery(api, org))
  const claims = useRead(waitingClaimsQuery(api))
  const queries = useQueryClient()
  const waiting = completeOf(claims)?.claims.filter((claim) => claim.org === org)
  useReadPeopleWhenGone(org, waiting)
  if (members.status === 'unreadable') return <p className="empty" role="alert">{failureText(t, errorOf(members.failures))}</p>
  if (members.status !== 'complete') return <Loading quiet><Skeleton kind="short" /></Loading>
  // A node with no list of claims (403, 404) has none to show and nothing to say.
  const isUnread = claims.status === 'unreadable' && !isNotTheOwner(errorOf(claims.failures))
  return (
    <>
      {isUnread ? (
        <p className="empty" role="alert">
          {t.members.claims.unread}{' '}
          <button type="button" className="btn quiet" onClick={() => void queries.invalidateQueries({ queryKey: ['claims'] })}>
            {t.settingsScreen.failed.retry}
          </button>
        </p>
      ) : null}
      {/* A list that has not been read offers no new link, since a new link would end a claim someone may be waiting on. */}
      <OrgMembersView members={members.value} claims={waiting} />
      <p className="muted mb-source">{t.members.source(`/api/orgs/${encodeURIComponent(org)}/members`)}</p>
    </>
  )
}
