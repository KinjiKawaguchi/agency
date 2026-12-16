import { useCallback, useState } from 'react'
import { SIDEBARS } from '../../../shared/sidebar/sidebars'
import { useSidebar, type SidebarControl } from '../../../shared/sidebar/useSidebar'
import { useMediaQuery } from '../../../shared/useMediaQuery'
import type { DrawerTab } from './PageDrawer'

/** The width below which the request is a screen of its own, and the drawer and Decide's menu cover the page. */
const PHONE = '(max-width: 719px)'

interface Drawer {
  /** The tab the drawer is open on, or null while it is hidden. */
  tab: DrawerTab | null
  /** The tab it opens on again. */
  lastTab: DrawerTab
  set: (tab: DrawerTab | null) => void
  sidebar: SidebarControl
  isPhone: boolean
}

/**
 * The drawer of a request's page. Wide, it is a sidebar: whether it is shown and how wide it is are kept in this browser, from one request to the next. On a phone it covers the page, so
 * it opens only when it is asked for there, and is closed when another request is opened.
 */
export function useDrawer(): Drawer {
  const sidebar = useSidebar(SIDEBARS.drawer)
  const isPhone = useMediaQuery(PHONE)
  const [lastTab, setLastTab] = useState<DrawerTab>('thread')
  const [isOpenOnPhone, setIsOpenOnPhone] = useState(false)
  const isOpen = isPhone ? isOpenOnPhone : !sidebar.isHidden
  const { setHidden } = sidebar
  const set = useCallback(
    (tab: DrawerTab | null) => {
      if (tab !== null) setLastTab(tab)
      if (isPhone) setIsOpenOnPhone(tab !== null)
      else setHidden(tab === null)
    },
    [isPhone, setHidden],
  )
  return { tab: isOpen ? lastTab : null, lastTab, set, sidebar, isPhone }
}
