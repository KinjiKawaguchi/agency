import { useCallback, useState } from 'react'
import { SIDEBARS, useSidebar, type SidebarControl } from '@/shared/sidebar'
import { useMediaQuery } from '@/shared/useMediaQuery'

/** The width below which the request is a screen of its own, and the comments and Decide's menu cover it. */
const PHONE = '(max-width: 719px)'

interface Drawer {
  isOpen: boolean
  set: (isOpen: boolean) => void
  sidebar: SidebarControl
  isPhone: boolean
}

/**
 * The drawer of a request's comments. Wide, it is a sidebar: whether it is shown and how wide it is are kept in this browser, from one request to the next. On a phone it covers the request, so
 * it opens only when it is asked for there, and is closed when another request is opened.
 */
export function useDrawer(): Drawer {
  const sidebar = useSidebar(SIDEBARS.drawer)
  const isPhone = useMediaQuery(PHONE)
  const [isOpenOnPhone, setIsOpenOnPhone] = useState(false)
  const { setHidden } = sidebar
  const set = useCallback((isOpen: boolean) => (isPhone ? setIsOpenOnPhone(isOpen) : setHidden(!isOpen)), [isPhone, setHidden])
  return { isOpen: isPhone ? isOpenOnPhone : !sidebar.isHidden, set, sidebar, isPhone }
}
