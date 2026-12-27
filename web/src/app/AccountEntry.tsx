import { useNavigate } from '@tanstack/react-router'
import { useState } from 'react'
import { useApi } from '../api/context'
import { meQuery } from '../api/queries'
import { Face } from '../people/Face'
import { useRead } from '../reading/useRead'
import { SidebarFooter, SidebarMenuButton, SidebarMenuWord } from '../shared/ui/sidebar'

const MENU = 'account-menu'

/** The viewer, at the foot of the menu: a press opens what is theirs, the limits of their subscriptions and the way out. */
export function AccountEntry() {
  const me = useRead(meQuery(useApi()))
  const navigate = useNavigate()
  const [AccountMenu, setAccountMenu] = useState<typeof import('./AccountMenu').default>()
  // Only an answer has a face to show: while the read is made, or when it failed, the foot of the menu is empty.
  if (me.status !== 'complete') return null
  const { label } = me.value.account
  /**
   * The first press loads the menu, with the part it opens in: the first load of a page does not carry them. Later presses are the browser's. Where it cannot be fetched, the press
   * leads to the account's row of the settings, which has the way out too, and nothing is kept of the failure: the next press tries again.
   */
  const press = (): void => {
    if (AccountMenu !== undefined) return
    import('./AccountMenu').then(
      (menu) => setAccountMenu(() => menu.default),
      () => void navigate({ to: '/settings', search: { item: 'account' } }),
    )
  }
  return (
    <SidebarFooter>
      <SidebarMenuButton aria-label={label} title={label} aria-haspopup="dialog" popoverTarget={MENU} onClick={press}>
        <Face label={label} kind="human" size="sm" />
        <SidebarMenuWord>{label}</SidebarMenuWord>
      </SidebarMenuButton>
      {AccountMenu === undefined ? null : <AccountMenu id={MENU} label={label} />}
    </SidebarFooter>
  )
}
