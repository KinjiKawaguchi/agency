import type { OrgChart } from '@/api/clientApi'
import { useApi } from '@/api/context'
import { membersQuery } from '@/api/lazyQueries/members'
import { aboutQuery, meQuery } from '@/api/queries'
import { useI18n } from '@/i18n'
import { completeOf } from '@/reading/reading'
import { isNotTheOwner } from '@/reading/useOwnerAccess'
import { useReadDetail } from '@/reading/useRead'
import { lazyPage } from '@/shared/lib/lazyPage'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { ReadFailure } from './ReadFailure'
import '@/i18n/areas/seatInvitation'
import '@/i18n/areas/orgUnits'

/** The topics and participants are for readers of the members answer alone. */
const SeatDetails = lazyPage(() => import('./SeatDetails'), () => <Skeleton kind="short" />)

/** The chart alone names neither the topics nor the people who answer. Only ask for the people of the org on this page. */
export function SeatAccess({ org, id, chart }: { org: string; id: string; chart: OrgChart }) {
  const { t } = useI18n()
  const api = useApi()
  const me = useReadDetail(meQuery(api))
  const about = useReadDetail(aboutQuery(api))
  const viewer = completeOf(me.reading)
  const capabilities = completeOf(about.reading)?.capabilities
  const eligible = viewer !== undefined && viewer.guest === undefined && capabilities?.includes('members') === true
  const query = membersQuery(api, org)
  const { reading, failure } = useReadDetail({ ...query, enabled: eligible && !isNotTheOwner(me.failure) && !isNotTheOwner(about.failure) })
  const fallback = <p className="muted">{t.orgUnits.seat.about}</p>
  if (!eligible || [me.failure, about.failure, failure].some(isNotTheOwner)) return fallback
  const members = completeOf(reading)
  const seat = members?.seats.find((one) => one.id === id)
  if (reading.status === 'loading') return <Loading quiet><Skeleton kind="short" /></Loading>
  if (members?.org !== org || seat === undefined || capabilities === undefined) {
    return <ReadFailure queryKey={query.queryKey} message={t.seatInvitation.detailsUnread} />
  }
  const unread = me.failure ? meQuery(api).queryKey : about.failure ? aboutQuery(api).queryKey : failure ? query.queryKey : undefined
  return <>
    {unread === undefined ? null : <ReadFailure queryKey={unread} message={t.seatInvitation.detailsUnread} />}
    <SeatDetails members={members} seat={seat} chart={chart} capabilities={capabilities} canMakeLink={unread === undefined} />
  </>
}
