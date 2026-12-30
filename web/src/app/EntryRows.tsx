import { useEffect, useRef, useState, type ReactNode } from 'react'
import { agentNamed, WhoCard, WhoName } from '@/entities/participant'
import { hasUndelivered, Undelivered } from '@/entities/message-delivery'
import { useI18n } from '../i18n'
import { SidebarMenuSub, SidebarMenuSubButton, SidebarMenuSubItem } from '../shared/ui/sidebar-sub'
import { shownCount } from '../shared/lib/navCount'
import { FIRST_ROWS } from './entryRoom'
import type { EntryRow } from './useEntryRows'
import '../shared/ui/theme.css'
import './entryRows.css'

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

/** What waits under an entry: the first few rows, and the open one wherever it stands, then a last one that brings all the rest in place. */
export default function EntryRows({ label, rows, isRoomHeld = false }: { label: string; rows: readonly EntryRow[]; /** Their room was held while they were read, so they take it at once. */ isRoomHeld?: boolean }): ReactNode {
  const { t } = useI18n()
  const [isWhole, setWhole] = useState(false)
  const drawn = rows.filter((row, at) => isWhole || at < FIRST_ROWS || row.isOpen)
  const rest = rows.length - drawn.length
  const list = useRef<HTMLUListElement>(null)
  // The pressed row goes with the press: the focus goes to the first row it brought, so that a keyboard stays where it was.
  const broughtFrom = useRef<number>(undefined)
  useEffect(() => {
    if (broughtFrom.current === undefined) return
    list.current?.children[broughtFrom.current]?.querySelector<HTMLElement>('[data-slot=sidebar-menu-sub-button]')?.focus()
    broughtFrom.current = undefined
  }, [isWhole])
  const bringAll = () => {
    broughtFrom.current = rows.findIndex((row, at) => at >= FIRST_ROWS && !row.isOpen)
    setWhole(true)
  }
  return (
    <SidebarMenuSub ref={list} aria-label={label} isRoomHeld={isRoomHeld}>
      {drawn.map((row, at) => (
        <SidebarMenuSubItem key={row.key} isAdded={at >= FIRST_ROWS}>
          <SidebarMenuSubButton render={row.link} isActive={row.isOpen} aria-current={row.isOpen ? 'page' : undefined} title={row.title}>
            {/* The space keeps the name and the count apart when they are read aloud; the row draws none. */}
            <span className="nav-row-name">
              <Called row={row} />
            </span>{' '}
            {row.agent !== undefined && hasUndelivered(row.agent) ? <Undelivered /> : row.unread === undefined ? null : (
              <>
                <span className="nav-row-count" aria-hidden="true">{shownCount(row.unread)}</span>
                <span className="sr-only">{t.desk.inbox.card.newReplies(row.unread)}</span>
              </>
            )}
          </SidebarMenuSubButton>
        </SidebarMenuSubItem>
      ))}
      {rest > 0 && (
        <SidebarMenuSubItem key="rest">
          <SidebarMenuSubButton onClick={bringAll}>{t.nav.rest(rest)}</SidebarMenuSubButton>
        </SidebarMenuSubItem>
      )}
    </SidebarMenuSub>
  )
}
