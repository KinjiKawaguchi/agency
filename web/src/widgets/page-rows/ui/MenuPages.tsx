import { useEffect, type ReactElement, type ReactNode } from 'react'
import { Icon } from '@/icons/Icon'
import type { IconName } from '@/icons/names'
import { SidebarMenuSub, SidebarMenuSubButton, SidebarMenuSubItem } from '@/shared/ui/sidebar-sub'
import { WaitingCount, type RowCount } from './WaitingCount'
import '@/shared/ui/theme.css'
import './pageRows.css'

/** One page under an entry of the main menu, and the link that opens it. */
export interface MenuPage {
  id: string
  icon: IconName
  title: string
  /** The menu's word for a title longer than its row; the row's name is the title all the same. */
  short?: string | undefined
  link: ReactElement<Record<string, unknown>>
  isOpen: boolean
}

/** What the main menu gives the pages of an entry, whichever entry it is. */
export interface MenuPagesProps {
  /** The entry's word: the name of the list. */
  label: string
  /** Told whether the open page has a row here, and that it has none when the rows go: the menu names the open page once. */
  onNamed: (isNamed: boolean) => void
}

/** The pages of an entry, under it in the main menu. A page whose offer is read later grows into its place. */
export function MenuPages({ label, onNamed, pages, waiting }: MenuPagesProps & { pages: readonly MenuPage[]; waiting?: RowCount | undefined }): ReactNode {
  const isNamed = pages.some((page) => page.isOpen)
  useEffect(() => {
    onNamed(isNamed)
    return () => onNamed(false)
  }, [isNamed, onNamed])
  return (
    <SidebarMenuSub aria-label={label}>
      {pages.map((page) => (
        <SidebarMenuSubItem key={page.id} isAdded>
          <SidebarMenuSubButton render={page.link} isActive={page.isOpen} aria-current={page.isOpen ? 'page' : undefined} title={page.title}>
            <Icon name={page.icon} />
            {page.short === undefined ? (
              <span className="page-row-name">{page.title}</span>
            ) : (
              <>
                <span className="page-row-name" aria-hidden="true">
                  {page.short}
                </span>
                <span className="sr-only">{page.title}</span>
              </>
            )}
            <WaitingCount row={page.id} waiting={waiting} />
          </SidebarMenuSubButton>
        </SidebarMenuSubItem>
      ))}
    </SidebarMenuSub>
  )
}
