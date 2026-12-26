import { Link } from '@tanstack/react-router'
import { lazy, Suspense, useEffect } from 'react'
import { useApi } from '../api/context'
import { meQuery } from '../api/queries'
import { useWaiting } from '../desk/useWaitingCount'
import { useI18n } from '../i18n'
import { Icon } from '../icons/Icon'
import { Face } from '../people/Face'
import { useRead } from '../reading/useRead'
import { Sidebar, SidebarContent, SidebarFooter, SidebarHeader, SidebarMenu, SidebarMenuButton, SidebarMenuItem, SidebarMenuWord, SidebarTrigger, useSidebar } from '../shared/ui/sidebar'
import { useMediaQuery } from '../shared/useMediaQuery'
import { useTheme } from '../theme/useTheme'
import type { Messages } from '../i18n/en'
import { NavBadge } from './NavBadge'
import { entryName, type NavCount } from '../shared/lib/navCount'
import type { Group } from './navGroups'
import { useEntryCounts } from './useEntryCounts'
import { useEntryRows, type EntryRow } from './useEntryRows'
import { useMainMenu } from './useMainMenu'
import '../shared/ui/frame.css'
import './shell.css'

/** Loaded once something waits, with the looks of the rows, so that the first load does not carry them. The menu works without them: when they cannot be fetched, the entries and their counts stand alone. */
const EntryRows = lazy(() => import('./EntryRows').catch(() => ({ default: () => null })))

/** The width below which the entries are a bar at the foot of the screen; from it they are a menu at the side. Width only, no device check. */
export const PHONE = '(max-width: 719px)'

/** The count an entry carries, if it has one: the inbox's requests, talk's new replies and the settings' approvals. */
function countOf(group: Group, counts: ReturnType<typeof useEntryCounts>): NavCount | undefined {
  if (group.key === 'desk') return counts.inbox
  if (group.key === 'talk') return counts.talk
  return group.key === 'settings' ? counts.approvals : undefined
}

/** What waits under an entry, if it is one that has rows. */
function rowsOf(group: Group, rows: ReturnType<typeof useEntryRows>): readonly EntryRow[] {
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

/** The viewer, at the foot of the menu: it opens the account's row of the settings. */
function AccountEntry() {
  const api = useApi()
  const me = useRead(meQuery(api))
  // Only an answer has a face to show: while the read is made, or when it failed, the foot of the menu is empty.
  return me.status !== 'complete' ? null : (
    <SidebarFooter>
      <SidebarMenuButton render={<Link to="/settings" search={{ item: 'account' }} />} aria-label={me.value.account.label} title={me.value.account.label}>
        <Face label={me.value.account.label} kind="human" size="sm" />
        <SidebarMenuWord>{me.value.account.label}</SidebarMenuWord>
      </SidebarMenuButton>
    </SidebarFooter>
  )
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

/**
 * The four entries of the main menu: at the side from 720 px wide, where the person folds it to its icons, and a bar at the foot of the screen below it. An entry has its icon and its
 * word and, for the three that have one, a badge that lies over the entry, so that a count coming or going moves nothing. At the side, what waits in the inbox and in talk stands under its entry.
 */
export function MainNav() {
  const { t } = useI18n()
  // The one place that applies the choice of color to the page; the settings row changes it.
  useTheme()
  const waiting = useWaiting()
  const counts = useEntryCounts()
  const rows = useEntryRows()
  const { groups, current, pagesOf } = useMainMenu()
  const isPhone = useMediaQuery(PHONE)
  const isOpen = useSidebar().state === 'expanded'

  useEffect(() => {
    document.title = waiting.status === 'known' && waiting.count > 0 ? `(${waiting.count}) ${t.app.name}` : t.app.name
  }, [waiting, t.app.name])

  return (
    <Sidebar id={MENU}>
      <SidebarHeader>
        <Fold />
        <SidebarMenuWord className="nav-name">{t.app.name}</SidebarMenuWord>
      </SidebarHeader>
      <SidebarContent>
        <nav aria-label={t.nav.label}>
          <SidebarMenu>
            {groups.map((group) => {
              const count = countOf(group, counts)
              const isCurrent = group === current
              const waitingRows = isPhone ? [] : rowsOf(group, rows)
              return (
                <SidebarMenuItem key={group.key}>
                  <SidebarMenuButton
                    // The open page is named once: by its row where that is shown, and otherwise by its entry.
                    render={<Link to={pagesOf(group)[0]?.to /* shown-ok(route): a path */ ?? '/desk'} activeOptions={{ exact: true }} aria-current={!isCurrent ? undefined : isOpen && waitingRows.some((row) => row.isOpen) ? 'true' : 'page'} />}
                    isActive={isCurrent}
                    aria-label={nameOf(group, count, t)}
                    title={group.label(t)}
                  >
                    <Icon name={group.icon} />
                    <SidebarMenuWord>{group.label(t)}</SidebarMenuWord>
                  </SidebarMenuButton>
                  {count === undefined ? null : <NavBadge count={count} />}
                  {waitingRows.length === 0 ? null : (
                    <Suspense fallback={null}>
                      <EntryRows label={nameOf(group, count, t) ?? group.label(t)} rows={waitingRows} />
                    </Suspense>
                  )}
                </SidebarMenuItem>
              )
            })}
          </SidebarMenu>
        </nav>
      </SidebarContent>
      {isPhone ? null : <AccountEntry />}
    </Sidebar>
  )
}
