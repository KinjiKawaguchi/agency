import { Link, useRouterState } from '@tanstack/react-router'
import { useStanding } from '@/guest/useStanding'
import { useI18n } from '@/i18n'
import { MenuPages, useOffers, type MenuPagesProps } from '@/widgets/page-rows'
import type { Approvals } from '../model/row'
import { openRowOf, ROWS } from './rows'
import { SIGNERS_ID } from './signers/signersRow'

/** The pages of the settings, under their entry in the main menu. */
export function SettingsMenu({ approvals, ...menu }: MenuPagesProps & { approvals: Approvals | undefined }) {
  const { t } = useI18n()
  const standing = useStanding()
  const rows = useOffers(ROWS, { isMember: standing.status === 'member', org: undefined })
  const selected = useRouterState({ select: (state) => (state.location.search as { item?: string }).item })
  const open = openRowOf(rows, selected, standing.status !== 'loading')
  return (
    <MenuPages
      {...menu}
      waiting={approvals === undefined ? undefined : { id: SIGNERS_ID, ...approvals }}
      pages={rows.map((row) => ({
        id: row.id,
        icon: row.icon,
        title: row.title(t),
        short: row.short?.(t),
        link: <Link to="/settings" search={{ item: row.id }} activeOptions={{ exact: true }} />,
        isOpen: row === open,
      }))}
    />
  )
}
