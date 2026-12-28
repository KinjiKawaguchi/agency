import { lazyPage } from '@/shared/lib/lazyPage'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { useOwnerOffer, type PageRow, type RowContext } from '@/widgets/page-rows'
import { useWaitingClaims, type WaitingClaims } from '../approvals/useWaitingClaims'
import '@/i18n/areas/orgPages'

/** The cards are fetched when the page is opened: the code of the org's pages is the part every page shares. */
const ApprovalsSection = lazyPage(() => import('../approvals/ApprovalsSection').then((section) => ({ default: section.ApprovalsSection })))

/** The page is there only while someone waits: a list that is empty, or that could not be read, has none. */
const accessOf = (waiting: WaitingClaims): { status: 'loading' | 'none' | 'available' } => {
  if (waiting.status === 'read') return { status: waiting.claims.length === 0 ? 'none' : 'available' }
  return { status: waiting.status === 'loading' ? 'loading' : 'none' }
}

function Detail({ context }: { context: RowContext }) {
  const waiting = useWaitingClaims({ isFollowed: true })
  return waiting.status === 'read' ? <ApprovalsSection claims={waiting.claims} org={context.org} /> : <Loading quiet><Skeleton kind="box" /></Loading>
}

export const approvalsRow: PageRow = {
  id: 'approvals',
  icon: 'person-check',
  title: (t) => t.orgPages.approvals,
  useOffer: (context: RowContext) => useOwnerOffer(context, accessOf(useWaitingClaims())),
  Detail,
}
