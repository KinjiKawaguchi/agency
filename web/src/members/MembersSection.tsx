import { useApi } from '../api/context'
import { failureText } from '../api/failure'
import { meQuery } from '../api/queries'
import { membersQuery } from '../api/lazyQueries/members'
import { useI18n } from '../i18n'
import { completeOf, errorOf } from '../reading/reading'
import { useRead } from '../reading/useRead'
import { OrgFilter } from '../shared/OrgFilter'
import { Loading, Skeleton } from '../shared/Skeleton'
import { useOrgScope } from '../shared/useOrgScope'
import { OrgMembersView } from './OrgMembersView'
import type { MembersAccess } from './useMembersAccess'
import './members.css'
import '../i18n/areas/members'

interface SectionProps {
  /** What the owner's read of the org's members has shown so far: the settings row reads it, for the list and for this. */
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
  if (members.status === 'unreadable') return <p className="empty" role="alert">{failureText(t, errorOf(members.failures))}</p>
  if (members.status !== 'complete') return <Loading quiet><Skeleton kind="short" /></Loading>
  return (
    <>
      <OrgMembersView members={members.value} />
      <p className="muted mb-source">{t.members.source(`/api/orgs/${encodeURIComponent(org)}/members`)}</p>
    </>
  )
}
