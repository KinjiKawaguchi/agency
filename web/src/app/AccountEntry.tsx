import { useRef, useState, type ReactNode, type RefObject } from 'react'
import { useApi } from '../api/context'
import { meQuery } from '../api/queries'
import { useI18n } from '../i18n'
import { Icon } from '../icons/Icon'
import { Face } from '../people/Face'
import { useRead } from '../reading/useRead'
import { SidebarFooter, SidebarMenuButton, SidebarMenuWord } from '../shared/ui/sidebar'

/** Where the menu cannot be fetched: said, with a way to fetch the page and its parts again. */
function NotLoaded() {
  const { t } = useI18n()
  return (
    <p className="account-failed" role="alert">
      {t.app.pageLoad.failed}{' '}
      <button type="button" className="btn" onClick={() => window.location.reload()}>
        {t.app.pageLoad.reload}
      </button>
    </p>
  )
}

const MENU = 'account-menu'

interface Viewer {
  /** The account's name as the node gives it, or, where that could not be read, what the button leads to. */
  label: string
  mark: ReactNode
}

/** Nothing while the read is made. Where it failed there is no face to show, but the way out stays. */
function useViewer(): Viewer | undefined {
  const { t } = useI18n()
  const me = useRead(meQuery(useApi()))
  if (me.status === 'complete') return { label: me.value.account.label, mark: <Face label={me.value.account.label} kind="human" size="sm" /> }
  return me.status === 'unreadable' ? { label: t.nav.account, mark: <Icon name="person" /> } : undefined
}

type AccountMenu = typeof import('./AccountMenu').default

/**
 * The menu and what a press of its button does. The first press loads the menu, with the part it opens in: the first load of a page does not carry them. Later presses are the
 * browser's. Where it could not be fetched, the next press tries again.
 */
function useMenu(label: string | undefined, under?: RefObject<HTMLElement | null>): { menu: ReactNode; press: () => void } {
  const [Loaded, setLoaded] = useState<AccountMenu | 'failed'>()
  const press = (): void => {
    if (Loaded !== undefined && Loaded !== 'failed') return
    import('./AccountMenu')
      .then((menu) => menu.default)
      .then(
        (Menu) => setLoaded(() => Menu),
        () => setLoaded('failed'),
      )
  }
  const menu = Loaded === undefined || label === undefined ? null : Loaded === 'failed' ? <NotLoaded /> : <Loaded id={MENU} label={label} under={under} />
  return { menu, press }
}

/** The viewer, at the foot of the menu: a press opens what is theirs, the limits of their subscriptions and the way out. */
export function AccountEntry() {
  const viewer = useViewer()
  const { menu, press } = useMenu(viewer?.label)
  if (viewer === undefined) return null
  const { label, mark } = viewer
  return (
    <SidebarFooter>
      <SidebarMenuButton aria-label={label} title={label} aria-haspopup="dialog" popoverTarget={MENU} onClick={press}>
        {mark}
        <SidebarMenuWord>{label}</SidebarMenuWord>
      </SidebarMenuButton>
      {menu}
    </SidebarFooter>
  )
}

/** The viewer's face alone, for the head of the settings on a phone, whose bar of entries has no room for it: a press opens the same menu, under the face. */
export function AccountFace() {
  const viewer = useViewer()
  const face = useRef<HTMLButtonElement>(null)
  const { menu, press } = useMenu(viewer?.label, face)
  if (viewer === undefined) return null
  const { label, mark } = viewer
  return (
    <>
      <button ref={face} type="button" className="account-face" aria-label={label} title={label} aria-haspopup="dialog" popoverTarget={MENU} onClick={press}>
        {mark}
      </button>
      {menu}
    </>
  )
}
