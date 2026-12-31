import { lazy, Suspense, useEffect, useState } from 'react'
import { useApi } from '../api/context'
import { aboutQuery } from '../api/queries'
import { useWaiting } from '@/entities/request'
import { useStanding } from '@/entities/viewer'
import { useI18n } from '../i18n'
import { Icon } from '../icons/Icon'
import { OrgMenu } from '../pages/org-pages'
import { SettingsMenu } from '../pages/settings'
import { useRead } from '@/shared/reading'
import { Sidebar, SidebarContent, SidebarHeader, SidebarMenu, SidebarMenuButton, SidebarMenuItem, SidebarMenuSubRoom, SidebarMenuWord, SidebarTrigger, useSidebar } from '../shared/ui/sidebar'
import { useMediaQuery } from '../shared/useMediaQuery'
import { useTheme } from '../theme/useTheme'
import type { Messages } from '../i18n/en'
import { AccountEntry } from './AccountEntry'
import { approvalsToSay, useCountsOfEntries, type EntryCounts } from './EntryCounts'
import { EntryLink } from './EntryLink'
import { keptLines } from './entryRoom'
import { NavBadge } from './NavBadge'
import { entryName, type NavCount } from '../shared/lib/navCount'
import type { Group, PagePath } from './navGroups'
import { useMainMenu } from './useMainMenu'
import { askAgain } from '../shared/lib/loading'
import '../shared/ui/frame.css'
import './shell.css'

// A phone has only counts. On larger screens the entries work while their rows load.
const DesktopRows = lazy(() => askAgain(() => import('./useEntryRows')).catch(() => ({ default: () => null })))

/** The width below which the entries are a bar at the foot of the screen; from it they are a menu at the side. Width only, no device check. */
export const PHONE = '(max-width: 719px)'

/** The count an entry carries, if it has one: the inbox's requests, talk's new replies, those who wait to join the organization and the settings' approvals. */
function countOf(group: Group, counts: EntryCounts): NavCount | undefined {
  if (group.key === 'desk') return counts.inbox
  if (group.key === 'talk') return counts.talk
  if (group.key === 'organization') return counts.joins
  return group.key === 'settings' ? counts.approvals : undefined
}

function saysOf(group: Group, t: Messages): { known: (count: number) => string; unreadable: string; join?: string } {
  if (group.key === 'desk') return { known: t.menuCounts.requestsMark, unreadable: t.menuCounts.requestsUnread }
  if (group.key === 'talk') return { known: t.desk.inbox.card.newReplies, unreadable: t.menuCounts.newRepliesUnread, join: t.menuCounts.newRepliesJoin }
  if (group.key === 'organization') return { known: t.menuCounts.joinsMark, unreadable: t.menuCounts.joinsUnread }
  return { known: t.menuCounts.devicesMark, unreadable: t.menuCounts.devicesUnread }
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
  isOffline: boolean
  showsSubmenu: boolean
}

/** Reserve the last known height even before the code that reads the rows arrives. */
function Waiting({ entry, label, status, onNamed }: { entry: 'desk' | 'talk'; label: string; status: NavCount['status'] | undefined; onNamed: (named: boolean) => void }) {
  const [held] = useState(() => keptLines(entry))
  return (
    <Suspense fallback={held > 0 ? <SidebarMenuSubRoom lines={held} /> : null}>
      <DesktopRows entry={entry} label={label} status={status} onNamed={onNamed} initialLines={held} />
    </Suspense>
  )
}

/** One entry: its link, its count, and at the side what stands under it. */
function Entry({ group, to, isCurrent, counts, isOffline, showsSubmenu }: EntryProps) {
  const { t } = useI18n()
  const isOpen = useSidebar().state === 'expanded'
  // Whether one of the pages under it names the page on screen.
  const [isNamed, setNamed] = useState(false)
  const label = group.label(t)
  const count = countOf(group, counts)
  const showsBadge = count !== undefined && (!isOffline || count.status === 'known')
  const name = nameOf(group, count, t)
  // The open page is named once: by its row where that is shown, and otherwise by its entry.
  const current = isOpen && isNamed ? 'true' : 'page'
  return (
    <SidebarMenuItem>
      <SidebarMenuButton render={<EntryLink to={to} aria-current={isCurrent ? current : undefined} />} isActive={isCurrent} aria-label={name} title={label}>
        <Icon name={group.icon} />
        <SidebarMenuWord>{label}</SidebarMenuWord>
      </SidebarMenuButton>
      {showsBadge ? <NavBadge count={count} /> : null}
      <Suspense fallback={null}>
        {isCurrent && showsSubmenu ? <PagesOf group={group} label={label} onNamed={setNamed} /> : null}
      </Suspense>
      {showsSubmenu && (group.key === 'desk' || group.key === 'talk') ? <Waiting entry={group.key} label={name ?? label} onNamed={setNamed} status={count?.status} /> : null}
    </SidebarMenuItem>
  )
}

/**
 * The four entries of the main menu: at the side from 720 px wide, where the person folds it to its icons, and a bar at the foot of the screen below it. An entry has its icon and its
 * word and, for those that have one, a badge that lies over the entry, so that a count coming or going moves nothing. At the side, what waits in the inbox and in talk stands under its entry,
 * and so do the pages of the organization and of the settings while that entry is open.
 */
export function MainNav({ isOffline }: { isOffline: boolean }) {
  const { t } = useI18n()
  // The one place that applies the choice of color to the page; the settings change it.
  useTheme()
  const waiting = useWaiting()
  const counts = useCountsOfEntries()
  const isPhone = useMediaQuery(PHONE)
  const { groups, linksOnly, current, pagesOf } = useMainMenu(isOffline)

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
              <Entry key={group.key} group={group} to={pagesOf(group)[0]?.to /* shown-ok(route): a path */ ?? '/desk'} isCurrent={group === current} counts={counts} isOffline={isOffline} showsSubmenu={!isPhone && !linksOnly} />
            ))}
          </SidebarMenu>
        </nav>
      </SidebarContent>
      {isPhone ? null : <AccountEntry />}
    </Sidebar>
  )
}
