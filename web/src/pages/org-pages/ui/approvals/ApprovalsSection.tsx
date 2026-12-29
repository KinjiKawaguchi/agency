import type { WaitingClaim } from '@/api/calls/seatClaims'
import { useApi } from '@/api/context'
import { failureText } from '@/api/failure'
import { membersQuery } from '@/api/lazyQueries/members'
import { meQuery } from '@/api/queries'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { completeOf, errorOf } from '@/reading/reading'
import { useRead } from '@/reading/useRead'
import { OrgFilter } from '@/shared/OrgFilter'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { useOrgScope } from '@/shared/useOrgScope'
import { useMembersAccess } from '../members/useMembersAccess'
import { ClaimCards } from './ClaimCards'
import { useClaimAnswers } from './useClaimAnswers'
import './approvals.css'
import '@/i18n/areas/members'
import '@/shared/ui/theme.css'

interface SectionProps {
  claims: readonly WaitingClaim[]
  /** The org the address names: shown alone until an org is chosen in the filter. */
  org: string | undefined
}

/**
 * The people who wait for the owner, under the org each is to join; its name is said where the owner has more than one. The orgs shown are those chosen for the members, which this page is
 * a part of: a choice made on either of the two holds on both.
 */
export function ApprovalsSection({ claims, org: named }: SectionProps) {
  const { t } = useI18n()
  const me = completeOf(useRead(meQuery(useApi())))
  const access = useMembersAccess()
  const scope = useOrgScope(me, 'members', access.status === 'available' ? access.orgs : [], named)
  const asked = scope.shown.filter((org) => claims.some((claim) => claim.org === org))
  const nameOf = (org: string) => (me !== undefined && me.orgs.length > 1 ? scope.labelOf(org) : undefined)
  return (
    <>
      <OrgFilter orgs={scope.options} chosen={scope.pressed} label={t.members.org} onChoose={scope.choose} />
      {asked.map((org) => (
        <section key={org} aria-label={nameOf(org)}>
          {nameOf(org) === undefined ? null : (
            <h3 className="approvals-org">
              <Icon name="org" />
              {nameOf(org)}
            </h3>
          )}
          <OrgApprovals org={org} claims={claims.filter((claim) => claim.org === org)} />
        </section>
      ))}
    </>
  )
}

/** What the org holds for the root key says whether a confirmation was sent already, so no card is drawn before it is read. */
function OrgApprovals({ org, claims }: { org: string; claims: readonly WaitingClaim[] }) {
  const { t } = useI18n()
  const members = useRead(membersQuery(useApi(), org))
  const answers = useClaimAnswers(org)
  if (members.status === 'unreadable') return <p className="empty" role="alert">{failureText(t, errorOf(members.failures))}</p>
  if (members.status !== 'complete') return <Loading quiet><Skeleton kind="box" /></Loading>
  return <ClaimCards claims={claims} held={members.value.held ?? [] /* stand-in-ok(optional): the node leaves `held` out when nothing waits, in an answer that has come */} answers={answers} />
}
