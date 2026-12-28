import { Link } from '@tanstack/react-router'
import { useStanding } from '@/guest/useStanding'
import { useI18n } from '@/i18n'
import { useOfferOfEach, type MenuPage, type PageRow, type RowContext, type RowMarkOf } from '@/widgets/page-rows'
import { useReadPeopleWhenGone } from './approvals/useClaimAnswers'
import { useWaitingClaims } from './approvals/useWaitingClaims'
import { ROWS, rowOf } from './rows'
import { useMissingKey } from './rows/recoveryKey'
import '@/i18n/areas/orgPages'

export interface OrgPagesNow {
  /** The chart and the pages the viewer has, each with the link that opens it. */
  pages: readonly MenuPage[]
  /** What the viewer has to do on a page, at the end of its row. */
  marks: readonly RowMarkOf[]
  /** The page that is open: `chart` also where the address names a page the viewer does not have, and `loading` until the node has said whether they have it. */
  open: PageRow | 'chart' | 'loading'
  context: RowContext
}

/** The pages of the organization for this viewer, and which of them is open. `selected` is the page the address names. */
export function useOrgPages(selected: unknown, org?: string): OrgPagesNow {
  const { t } = useI18n()
  const context: RowContext = { isMember: useStanding().status === 'member', org }
  const offers = useOfferOfEach(ROWS, context)
  const missingKey = useMissingKey()
  const claims = useWaitingClaims()
  useReadPeopleWhenGone(claims.status === 'read' ? claims.claims : undefined)
  const offerOf = (row: PageRow) => offers[ROWS.indexOf(row)]
  const asked = rowOf(selected, (row) => offerOf(row) !== 'no')
  const offer = asked === undefined ? 'no' : offerOf(asked)
  const open = asked !== undefined && offer === 'yes' ? asked : offer === 'loading' ? 'loading' : 'chart'
  const count = claims.status === 'read' ? claims.claims.length : 0
  const waiting: RowMarkOf | undefined = count === 0 ? undefined : { id: 'approvals', count, label: t.orgPages.waiting(count) }
  const chart: MenuPage = {
    id: 'chart',
    icon: 'org',
    title: t.orgPages.chart,
    link: <Link to="/org/{-$org}/{-$unit}" params={{ org: undefined, unit: undefined }} activeOptions={{ exact: true }} />,
    isOpen: open === 'chart',
  }
  const rows = ROWS.filter((_row, index) => offers[index] === 'yes').map((row): MenuPage => ({
    id: row.id,
    icon: row.icon,
    title: row.title(t),
    link: <Link to="/org/{-$org}/{-$unit}" params={{ org: undefined, unit: undefined }} search={{ page: row.id }} activeOptions={{ exact: true }} />,
    isOpen: row === open,
  }))
  return { pages: [chart, ...rows], marks: [waiting, missingKey].filter((mark) => mark !== undefined), open, context }
}
