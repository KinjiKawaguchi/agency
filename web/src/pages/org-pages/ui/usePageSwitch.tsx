import { cloneElement, useRef, useState, type MouseEvent, type ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { PlainButton } from '@/shared/ui/plain-button'
import { Popover } from '@/shared/ui/popover'
import { useSidebar } from '@/shared/ui/sidebar'
import { useMediaQuery } from '@/shared/useMediaQuery'
import { RowMark, type MenuPage, type RowMarkOf } from '@/widgets/page-rows'
import '@/i18n/areas/orgPages'
import '@/shared/ui/theme.css'
import './orgPages.css'

const PHONE = '(max-width: 719px)'
const PAGES = 'org-pages-list'

/** The links leave the page as they are pressed: the list they are in closes, also where the page they open is the one on screen. */
const close = (event: MouseEvent<HTMLElement>) => event.currentTarget.closest<HTMLElement>('[popover]')?.hidePopover()

/** The pages, each a link. */
const Pages = ({ pages, marks }: { pages: readonly MenuPage[]; marks: readonly RowMarkOf[] }) => (
  <ul>
    {pages.map((page) => (
      <li key={page.id}>
        {cloneElement(
          page.link,
          { 'aria-current': page.isOpen ? 'page' : undefined, onClick: close },
          <>
            <Icon name={page.icon} />
            {page.title}
            <RowMark row={page.id} marks={marks} />
          </>,
        )}
      </li>
    ))}
  </ul>
)

/**
 * The name of the open page as a button that opens the other pages, and what it opens: for a phone and for a folded menu, where the main menu does not show them. Nothing where it does, or
 * where there is no other page. The two are given apart, so that the list is not inside the heading the name is in.
 */
export function usePageSwitch(pages: readonly MenuPage[], marks: readonly RowMarkOf[]): { name: ReactNode; list: ReactNode } {
  const { t } = useI18n()
  const isPhone = useMediaQuery(PHONE)
  const isInMenu = useSidebar().state === 'expanded' && !isPhone
  const button = useRef<HTMLButtonElement>(null)
  const [place, setPlace] = useState<{ top: number; left: number }>()
  const [isOpen, setOpen] = useState(false)
  const open = pages.find((page) => page.isOpen)
  if (isInMenu || open === undefined || pages.length < 2) return { name: null, list: null }
  const waiting = marks.find((mark) => mark.count !== undefined && mark.id !== open.id)

  // It stands under the name, and goes with it as the page scrolls.
  const stand = () => {
    const at = button.current?.getBoundingClientRect()
    if (at !== undefined) setPlace({ top: at.bottom + window.scrollY + 4, left: at.left + window.scrollX })
  }
  return {
    name: (
      <PlainButton ref={button} look="heading" className="org-page-name" aria-haspopup="dialog" aria-expanded={isOpen} popoverTarget={PAGES}>
        <span className="org-page-word">
          <Icon name={open.icon} />
          {open.title}
        </span>
        <Icon name="open" />
        {/* Where the menu does not show the pages, the name says how many wait on another of them. */}
        {waiting === undefined ? null : <RowMark row={waiting.id} marks={[waiting]} />}
      </PlainButton>
    ),
    list: (
      <Popover id={PAGES} className="org-pages-list" aria-label={t.orgPages.pages} style={place} onBeforeToggle={stand} onToggle={(event) => setOpen(event.newState === 'open')}>
        <Pages pages={pages} marks={marks} />
      </Popover>
    ),
  }
}
