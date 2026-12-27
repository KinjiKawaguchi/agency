import { useState, type ReactNode } from 'react'
import { useI18n } from '../i18n'
import { SidebarMenuSub, SidebarMenuSubButton, SidebarMenuSubItem } from '../shared/ui/sidebar-sub'
import { shownCount } from '../shared/lib/navCount'
import type { EntryRow } from './useEntryRows'
import '../shared/ui/theme.css'

/** How many rows stand under an entry at first, and how many more a press brings. */
const FIRST = 3
const MORE = 10

/** What waits under an entry: the first few rows, and the open one wherever it stands, then a last one that brings more of them in place, until all are there and it takes them back. */
export default function EntryRows({ label, rows }: { label: string; rows: readonly EntryRow[] }): ReactNode {
  const { t } = useI18n()
  const [shown, setShown] = useState(FIRST)
  const drawn = rows.filter((row, at) => at < shown || row.isOpen)
  const rest = rows.length - drawn.length
  // Rows go while they are unfolded, as each request is decided: the last row stays only as long as a press on it would take one back.
  const canFold = shown > FIRST && rows.some((row, at) => at >= FIRST && !row.isOpen)
  return (
    <SidebarMenuSub aria-label={label}>
      {drawn.map((row, at) => (
        <SidebarMenuSubItem key={row.key} isAdded={at >= FIRST}>
          <SidebarMenuSubButton render={row.link} isActive={row.isOpen} aria-current={row.isOpen ? 'page' : undefined} title={row.title}>
            {/* The space keeps the name and the count apart when they are read aloud; the row draws none. */}
            <span className="nav-row-name">{row.name}</span>{' '}
            {row.unread === undefined ? null : (
              <>
                <span className="nav-row-count" aria-hidden="true">{shownCount(row.unread)}</span>
                <span className="sr-only">{t.desk.inbox.card.newReplies(row.unread)}</span>
              </>
            )}
          </SidebarMenuSubButton>
        </SidebarMenuSubItem>
      ))}
      {(rest > 0 || canFold) && (
        <SidebarMenuSubItem key="rest">
          <SidebarMenuSubButton aria-expanded={rest <= 0} onClick={() => setShown(rest > 0 ? shown + MORE : FIRST)}>
            {rest > 0 ? t.nav.rest(rest) : t.nav.fewer}
          </SidebarMenuSubButton>
        </SidebarMenuSubItem>
      )}
    </SidebarMenuSub>
  )
}
