import { useState, type ReactNode } from 'react'
import { agentNamed, WhoCard, WhoName } from '@/entities/participant'
import { useI18n } from '../i18n'
import { SidebarMenuSub, SidebarMenuSubButton, SidebarMenuSubItem } from '../shared/ui/sidebar-sub'
import { shownCount } from '../shared/lib/navCount'
import { FIRST_ROWS } from './entryRoom'
import type { EntryRow } from './useEntryRows'
import '../shared/ui/theme.css'

/** How many more rows a press brings. */
const MORE = 10

/** The words of a row: a request's title, or the name of the agent of a conversation, with their card. */
function Called({ row: { name, team, agent } }: { row: EntryRow }): ReactNode {
  const drawn = team === undefined ? name : <WhoName name={name} team={team} />
  if (agent === undefined) return drawn
  return (
    <WhoCard who={agentNamed(agent)}>
      <span>{drawn}</span>
    </WhoCard>
  )
}

/** What waits under an entry: the first few rows, and the open one wherever it stands, then a last one that brings more of them in place, until all are there and it takes them back. */
export default function EntryRows({ label, rows, isRoomHeld = false }: { label: string; rows: readonly EntryRow[]; /** Their room was held while they were read, so they take it at once. */ isRoomHeld?: boolean }): ReactNode {
  const { t } = useI18n()
  const [shown, setShown] = useState(FIRST_ROWS)
  const drawn = rows.filter((row, at) => at < shown || row.isOpen)
  const rest = rows.length - drawn.length
  // Rows go while they are unfolded, as each request is decided: the last row stays only as long as a press on it would take one back.
  const canFold = shown > FIRST_ROWS && rows.some((row, at) => at >= FIRST_ROWS && !row.isOpen)
  return (
    <SidebarMenuSub aria-label={label} isRoomHeld={isRoomHeld}>
      {drawn.map((row, at) => (
        <SidebarMenuSubItem key={row.key} isAdded={at >= FIRST_ROWS}>
          <SidebarMenuSubButton render={row.link} isActive={row.isOpen} aria-current={row.isOpen ? 'page' : undefined} title={row.title}>
            {/* The space keeps the name and the count apart when they are read aloud; the row draws none. */}
            <span className="nav-row-name">
              <Called row={row} />
            </span>{' '}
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
          <SidebarMenuSubButton aria-expanded={rest <= 0} onClick={() => setShown(rest > 0 ? shown + MORE : FIRST_ROWS)}>
            {rest > 0 ? t.nav.rest(rest) : t.nav.fewer}
          </SidebarMenuSubButton>
        </SidebarMenuSubItem>
      )}
    </SidebarMenuSub>
  )
}
