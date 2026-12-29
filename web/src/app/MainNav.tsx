import { lazy, Suspense, useEffect, useState } from 'react'
import { useApi } from '../api/context'
import { aboutQuery } from '../api/queries'
import { useWaiting } from '@/entities/request'
import { useStanding } from '../guest/useStanding'
import { useI18n } from '../i18n'
import { Icon } from '../icons/Icon'
import { OrgMenu } from '../pages/org-pages'
import { SettingsMenu } from '../pages/settings'
import { useRead } from '../reading/useRead'
import { Sidebar, SidebarContent, SidebarHeader, SidebarMenu, SidebarMenuButton, SidebarMenuItem, SidebarMenuSubRoom, SidebarMenuWord, SidebarTrigger, useSidebar } from '../shared/ui/sidebar'
import { useMediaQuery } from '../shared/useMediaQuery'
import { useTheme } from '../theme/useTheme'
import type { Messages } from '../i18n/en'
import { AccountEntry } from './AccountEntry'
import { approvalsToSay, useCountsOfEntries } from './EntryCounts'
import { EntryLink } from './EntryLink'
import { keepLines, keptLines, linesOf } from './entryRoom'
import { NavBadge } from './NavBadge'
import { entryName, type NavCount } from '../shared/lib/navCount'
import type { Group, PagePath } from './navGroups'
import type { EntryCounts } from './useEntryCounts'
import { useEntryRows, type EntryRow } from './useEntryRows'
import { useMainMenu } from './useMainMenu'
import { askAgain } from '../shared/lib/loading'
import '../shared/ui/frame.css'
import './shell.css'

/** Loaded once something waits, with the looks of the rows, so that the first load does not carry them. The menu works without them: when they cannot be fetched, the entries and their counts stand alone. */
const EntryRows = lazy(() => askAgain(() => import('./EntryRows')).catch(() => ({ default: () => null })))

/** The width below which the entries are a bar at the foot of the screen; from it they are a menu at the side. Width only, no device check. */
export const PHONE = '(max-width: 719px)'

/** The count an entry carries, if it has one: the inbox's requests, talk's new replies and the settings' approvals. */
function countOf(group: Group, counts: EntryCounts): NavCount | undefined {
  if (group.key === 'desk') return counts.inbox
  if (group.key === 'talk') return counts.talk
  return group.key === 'settings' ? counts.approvals : undefined
}

/** What waits under an entry, if it is one that has rows; undefined while it is read. */
function rowsOf(group: Group, rows: ReturnType<typeof useEntryRows>): readonly EntryRow[] | undefined {
  if (group.key === 'desk') return rows.inbox
  return group.key === 'talk' ? rows.talk : []
}

function saysOf(group: Group, t: Messages): { known: (count: number) => string; unreadable: string; join?: string } {
  if (group.key === 'desk') return { known: t.notices.requestsMark, unreadable: t.notices.requestsUnread }
  if (group.key === 'talk') return { known: t.desk.inbox.card.newReplies, unreadable: t.notices.newRepliesUnread, join: t.notices.newRepliesJoin }
  return { known: t.notices.devicesMark, unreadable: t.notices.devicesUnread }
}

function nameOf(group: Group, count: NavCount | undefined, t: Messages): string | undefined {
  return count === undefined ? undefined : entryName(group.label(t), count, saysOf(group, t))
}

/** The pages of the entry that is open, for the two that have several. */
function PagesOf({ group, label, onNamed }: { group: Group; label: string; onNamed: (isNamed: boolean) => void }) {
  const { t } = useI18n()
  const counts = useCountsOfEntries()
  if (group.key === 'organization') return <OrgMenu label={label} onNamed={onNamed} />
  return group.key === 'settings' ? <SettingsMenu label={label} onNamed={onNamed} approvals={approvalsToSay(counts, t)} /> : null
}

/** The version the home node says it is, once it has said it. A member the node hosts is not told it, and it is not asked for them: the answer would stand in the cache that talk's access reads. */
function Version() {
  const isMember = useStanding().status === 'member'
  const about = useRead({ ...aboutQuery(useApi()), enabled: isMember })
  return isMember && about.status === 'complete' ? <small> v{about.value.node}</small> : null
}

const MENU = 'main-menu'

/** Folds the menu to its icons, and opens it to its words. */
function Fold() {
  const { t } = useI18n()
  const { state } = useSidebar()
  const word = state === 'expanded' ? t.nav.fold : t.nav.unfold
  return (
    <SidebarTrigger aria-controls={MENU} aria-label={word} title={word}>
      <Icon name="dock" />
    </SidebarTrigger>
  )
}

interface EntryProps {
  group: Group
  to: PagePath
  isCurrent: boolean
  counts: EntryCounts
  /** What waits under it; undefined while it is read. */
  rows: readonly EntryRow[] | undefined
}

/** A conversation that is open has its row with no new reply too; the next visit does not find it there. */
const lastingRows = (entry: string, rows: readonly EntryRow[]): readonly EntryRow[] => (entry === 'talk' ? rows.filter((row) => row.unread !== undefined) : rows)

/**
 * What waits under an entry. While it is read, the room it took the last time is held, so that the entries below stay where they are when it comes. Where a part of it cannot be read, that room
 * stays for this visit under the rows that are there. The next visit holds what the rows took, so that no room is left for good for a team that never answers.
 */
function Waiting({ entry, label, rows, status }: { entry: string; label: string; rows: readonly EntryRow[] | undefined; /** What the entry's count says of the read. */ status: NavCount['status'] | undefined }) {
  const [held, setHeld] = useState(() => keptLines(entry))
  const lines = rows === undefined ? held : linesOf(rows)
  const kept = rows === undefined || (status !== 'known' && status !== 'unreadable') ? undefined : linesOf(lastingRows(entry, rows))
  // Once every part was read, no more room is held than the rows take: what comes later grows into its place, and a later read that fails opens no gap.
  if (rows !== undefined && status !== 'unreadable' && held > lines) setHeld(lines)
  useEffect(() => {
    if (kept !== undefined) keepLines(entry, kept)
  }, [entry, kept])
  const room = held > 0 ? <SidebarMenuSubRoom lines={lines} /> : null
  if (rows === undefined) return room
  return (
    <>
      {rows.length === 0 ? null : (
        <Suspense fallback={room}>
          <EntryRows label={label} rows={rows} isRoomHeld={held > 0} />
        </Suspense>
      )}
      {status === 'unreadable' && held > lines ? <SidebarMenuSubRoom lines={held - lines} /> : null}
    </>
  )
}

/** One entry: its link, its count, and at the side what stands under it. */
function Entry({ group, to, isCurrent, counts, rows }: EntryProps) {
  const { t } = useI18n()
  const isPhone = useMediaQuery(PHONE)
  const isOpen = useSidebar().state === 'expanded'
  // Whether one of the pages under it names the page on screen.
  const [isNamed, setNamed] = useState(false)
  const label = group.label(t)
  const count = countOf(group, counts)
  const name = nameOf(group, count, t)
  // The open page is named once: by its row where that is shown, and otherwise by its entry.
  const current = isOpen && (isNamed || rows?.some((row) => row.isOpen) === true) ? 'true' : 'page'
  return (
    <SidebarMenuItem>
      <SidebarMenuButton render={<EntryLink to={to} aria-current={isCurrent ? current : undefined} />} isActive={isCurrent} aria-label={name} title={label}>
        <Icon name={group.icon} />
        <SidebarMenuWord>{label}</SidebarMenuWord>
      </SidebarMenuButton>
      {count === undefined ? null : <NavBadge count={count} />}
      <Suspense fallback={null}>
        {isCurrent && !isPhone ? <PagesOf group={group} label={label} onNamed={setNamed} /> : null}
      </Suspense>
      {isPhone || (group.key !== 'desk' && group.key !== 'talk') ? null : <Waiting entry={group.key} label={name ?? label} rows={rows} status={count?.status} />}
    </SidebarMenuItem>
  )
}

/**
 * The four entries of the main menu: at the side from 720 px wide, where the person folds it to its icons, and a bar at the foot of the screen below it. An entry has its icon and its
 * word and, for the three that have one, a badge that lies over the entry, so that a count coming or going moves nothing. At the side, what waits in the inbox and in talk stands under its entry,
 * and so do the pages of the organization and of the settings while that entry is open.
 */
export function MainNav() {
  const { t } = useI18n()
  // The one place that applies the choice of color to the page; the settings change it.
  useTheme()
  const waiting = useWaiting()
  const counts = useCountsOfEntries()
  const rows = useEntryRows()
  const { groups, current, pagesOf } = useMainMenu()
  const isPhone = useMediaQuery(PHONE)

  useEffect(() => {
    document.title = waiting.status === 'known' && waiting.count > 0 ? `(${waiting.count}) ${t.app.name}` : t.app.name
  }, [waiting, t.app.name])

  return (
    <Sidebar id={MENU}>
      <SidebarHeader>
        <Fold />
        <SidebarMenuWord className="nav-name">
          {t.app.name}
          <Version />
        </SidebarMenuWord>
      </SidebarHeader>
      <SidebarContent>
        <nav aria-label={t.nav.label}>
          <SidebarMenu>
            {groups.map((group) => (
              <Entry key={group.key} group={group} to={pagesOf(group)[0]?.to /* shown-ok(route): a path */ ?? '/desk'} isCurrent={group === current} counts={counts} rows={isPhone ? [] : rowsOf(group, rows)} />
            ))}
          </SidebarMenu>
        </nav>
      </SidebarContent>
      {isPhone ? null : <AccountEntry />}
    </Sidebar>
  )
}
