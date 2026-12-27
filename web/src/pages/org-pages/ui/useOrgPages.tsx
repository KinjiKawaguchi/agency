import { Link } from '@tanstack/react-router'
import { useStanding } from '@/guest/useStanding'
import { useI18n } from '@/i18n'
import { useOfferOfEach, type MenuPage, type PageRow, type RowContext, type RowMarkOf } from '@/widgets/page-rows'
import { ROWS } from './rows'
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
  const asked = ROWS.findIndex((row) => row.id === selected)
  const offer = offers[asked]
  const open = offer === 'yes' ? (ROWS[asked] as PageRow) : offer === 'loading' ? 'loading' : 'chart'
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
  return { pages: [chart, ...rows], marks: missingKey === undefined ? [] : [missingKey], open, context }
}
