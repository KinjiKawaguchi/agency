import type { ClaimLinkStatus } from '@/api/calls/seatClaims'
import type { OrgParty } from '@/api/clientApi'
import { useApi } from '@/api/context'
import { invitationQuery, waitingClaimsQuery } from '@/api/lazyQueries/members'
import { InviteForm } from '@/features/invite-seat'
import { useI18n } from '@/i18n'
import { completeOf } from '@/reading/reading'
import { isNotTheOwner } from '@/reading/useOwnerAccess'
import { useReadDetail } from '@/reading/useRead'
import { Part } from '@/shared/Part'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { ReadFailure } from './ReadFailure'
import '@/i18n/areas/members'
import '@/i18n/areas/seatInvitation'

interface Seat {
  org: string
  seat: OrgParty
}

export function Invitation({ org, seat, capabilities, canMakeLink }: Seat & { capabilities: readonly string[]; canMakeLink: boolean }) {
  const text = useI18n().t.seatInvitation
  const canRead = capabilities.includes('claimLinkStatus')
  const canMake = capabilities.includes('claimLinkMaking')
  if (!canRead && !canMake) return null
  return (
    <Part title={text.title} icon="person-add" about={canMake ? text.how : undefined} className="seat-invitation">
      {canRead ? <Current org={org} seat={seat} canMake={canMake} canMakeLink={canMakeLink} /> : <WithoutStatus org={org} seat={seat} canMakeLink={canMakeLink} />}
    </Part>
  )
}

function Current({ org, seat, canMake, canMakeLink }: Seat & { canMake: boolean; canMakeLink: boolean }) {
  const text = useI18n().t.seatInvitation
  const query = invitationQuery(useApi(), org, seat.id)
  const { reading, failure } = useReadDetail(query)
  const status = failure ? undefined : completeOf(reading)
  const isLoading = reading.status === 'loading'
  const mayOffer = canMake && status?.state !== 'used' && !isNotTheOwner(failure)
  return (
    <>
      {isLoading ? <Loading quiet><Skeleton kind="short" /></Loading> : status === undefined ? <ReadFailure queryKey={query.queryKey} message={text.unread} /> : <State status={status} hasForm={mayOffer} />}
      {mayOffer && status?.state === 'waiting' ? <p className="muted seat-replace">{text.replace}</p> : null}
      {mayOffer ? <InviteForm org={org} seat={seat} autoFocus={false} canMake={canMakeLink && status !== undefined} /> : null}
    </>
  )
}

function State({ status, hasForm }: { status: ClaimLinkStatus; hasForm: boolean }) {
  const { t, fmt } = useI18n()
  if (hasForm && status.state === 'none') return null
  const text = t.seatInvitation
  const until = status.state === 'none' ? undefined : status.until
  return (
    <p role="status" className="seat-status">
      {text[status.state]}
      {until === undefined ? null : <time dateTime={until}>{text.until} {fmt.dateTime(until)}</time>}
    </p>
  )
}

/** Without the single-seat read, use the members page's safeguard. The list of people waiting says nothing about unredeemed links. */
function WithoutStatus({ org, seat, canMakeLink }: Seat & { canMakeLink: boolean }) {
  const { t } = useI18n()
  const query = waitingClaimsQuery(useApi())
  const { reading, failure } = useReadDetail(query)
  const claims = completeOf(reading)?.claims
  const isLoading = reading.status === 'loading'
  if (isNotTheOwner(failure)) return <ReadFailure queryKey={query.queryKey} message={t.members.claims.unread} />
  if (!failure && claims?.some((claim) => claim.org === org && claim.seat === seat.id)) return <p>{t.seatInvitation.used}</p>
  return <>
    {isLoading ? <Loading quiet><Skeleton kind="short" /></Loading> : (failure || claims === undefined) && <ReadFailure queryKey={query.queryKey} message={t.members.claims.unread} />}
    <InviteForm org={org} seat={seat} autoFocus={false} canMake={canMakeLink && !failure && claims !== undefined} />
  </>
}
