import { useMembersAccess } from '../members/useMembersAccess'
import { useHistoryAccess } from '../history/useHistoryAccess'
import { useTalkAccess } from '../talk/useTalkAccess'
import { useTicketsAccess } from '../tickets/useTicketsAccess'
import { useOutcomesAccess } from '../outcomes/useOutcomesAccess'
import { Link, useRouterState } from '@tanstack/react-router'
import { useEffect } from 'react'
import { useQuery } from '@tanstack/react-query'
import { useApi } from '../api/context'
import { devicesQuery, meQuery } from '../api/queries'
import { enrollmentOf } from '../device/enrollment'
import { useDeviceKey } from '../device/useDeviceKey'
import { useStanding } from '../guest/useStanding'
import { useWaiting, type Waiting } from '../desk/useWaitingCount'
import { useI18n } from '../i18n'
import { LOCALES, LOCALE_NAMES, isLocale } from '../i18n/locale'
import { isNativeApp } from '../nodes/homeNodes'
import { useHomeNodes } from '../nodes/useHomeNodes'
import { Face } from '../people/Face'
import type { Messages } from '../i18n/en'
import { THEMES, useTheme, type Theme } from '../theme/useTheme'
import './shell.css'

const THEME_LABELS = (t: ReturnType<typeof useI18n>['t']): Record<Theme, string> => ({
  auto: t.settings.themeAuto,
  light: t.settings.themeLight,
  dark: t.settings.themeDark,
})

type PagePath = '/desk' | '/overview' | '/org' | '/tickets' | '/talk' | '/members' | '/history' | '/people' | '/costs' | '/evaluation' | '/live' | '/outcomes' | '/settings'

interface Group {
  key: 'desk' | 'overview' | 'organization' | 'results' | 'devices'
  /** The pages of the group, the one a click on the group opens first. */
  pages: ReadonlyArray<{ to: PagePath; label: (t: Messages) => string }>
  label: (t: Messages) => string
}

/** The main menu has one entry per group, so a phone shows four; a group of several pages lists them in a menu of its own. */
const DESK: Group = { key: 'desk', label: (t) => t.nav.desk, pages: [{ to: '/desk', label: (t) => t.nav.desk }, { to: '/talk', label: (t) => t.nav.talk }] }

/** A member the node hosts has two entries: their decisions, and their devices. (Talk is in the decisions' group, and the node never offers it to them.) */
const GUEST_GROUPS: readonly Group[] = [DESK, { key: 'devices', label: (t) => t.nav.settings, pages: [{ to: '/settings', label: (t) => t.nav.settings }] }]

const GROUPS: readonly Group[] = [
  DESK,
  { key: 'overview', label: (t) => t.nav.overview, pages: [{ to: '/overview', label: (t) => t.nav.overview }] },
  {
    key: 'organization',
    label: (t) => t.nav.organization,
    pages: [
      { to: '/org', label: (t) => t.nav.org },
      { to: '/tickets', label: (t) => t.nav.tickets },
      { to: '/members', label: (t) => t.nav.members },
      { to: '/history', label: (t) => t.nav.history },
      { to: '/people', label: (t) => t.nav.people },
    ],
  },
  {
    key: 'results',
    label: (t) => t.nav.results,
    pages: [
      { to: '/costs', label: (t) => t.nav.costs },
      { to: '/evaluation', label: (t) => t.nav.evaluation },
      { to: '/live', label: (t) => t.nav.live },
      { to: '/outcomes', label: (t) => t.nav.outcomes },
    ],
  },
]

/** The tab's count: a pill that is a placeholder while the teams are read, the number when it is known and above 0, and nothing for a 0 or for a count that cannot be known. */
function WaitingCount({ waiting }: { waiting: Waiting }) {
  if (waiting.status === 'loading') return <span className="nav-count skeleton-count" aria-hidden="true" />
  return waiting.status === 'known' && waiting.count > 0 ? <span className="nav-count">{waiting.count}</span> : null
}

const isOn = (path: string, to: PagePath): boolean => path === to || path.startsWith(`${to}/`)

export function AppBar() {
  const { t, locale, setLocale } = useI18n()
  const { theme, setTheme } = useTheme()
  const waiting = useWaiting()
  const standing = useStanding()
  const { nodes, listed } = useHomeNodes()
  const api = useApi()
  const me = useQuery(meQuery(api)).data
  const key = useDeviceKey()
  const devices = useQuery(devicesQuery(api))
  // The devices this one can approve: other devices' requests, and only once this device is added in some org.
  const isReadingApprovals = key.status === 'ready' && devices.isPending
  const approvals = devices.data === undefined || key.status !== 'ready' || enrollmentOf(key.key.publicKey, devices.data).status !== 'enrolled' ? 0 : devices.data.requests.filter((request) => request.publicKey !== key.key.publicKey).length
  // Once the owner lists another home node, every tab says which one it is, so the work node cannot be taken for the personal one.
  const nodeName = listed.length === 0 || isNativeApp() ? undefined : (nodes.self ?? window.location.host)
  const themeLabels = THEME_LABELS(t)
  const path = useRouterState({ select: (state) => state.location.pathname })
  const outcomes = useOutcomesAccess()
  const members = useMembersAccess()
  const history = useHistoryAccess()
  const tickets = useTicketsAccess()
  const talk = useTalkAccess()
  // An owner's page is in the menu only once the owner's read has answered: no entry while it is read, and none for anyone else.
  const isShown = (page: PagePath): boolean => {
    if (page === '/outcomes') return outcomes.status === 'available'
    if (page === '/members') return members.status === 'available'
    if (page === '/history') return history.status === 'available'
    if (page === '/tickets') return tickets.status === 'available'
    if (page === '/talk') return talk.status === 'available'
    return true
  }
  const pagesOf = (group: Group): Group['pages'] => group.pages.filter((page) => isShown(page.to /* shown-ok(route): a path */))
  // Until the node has said who the viewer is, no entry is shown: a guest is not offered the owner's pages for a moment.
  const groups = standing.status === 'guest' ? GUEST_GROUPS : standing.status === 'loading' ? [] : GROUPS
  const current = groups.find((group) => pagesOf(group).some((page) => isOn(path, page.to /* shown-ok(route): a path */)))

  useEffect(() => {
    document.title = waiting.status === 'known' && waiting.count > 0 ? `(${waiting.count}) ${t.app.name}` : t.app.name
  }, [waiting, t.app.name])

  return (
    <header className="appbar">
      <div className="appbar-in">
        <Link className="brand" to="/desk">
          <span className="brand-seal" aria-hidden="true" />
          {t.app.name}
        </Link>
        {nodeName === undefined ? null : <Link className="node-chip" to="/settings" search={{ item: 'node' }} title={t.devices.homeNodeTitle}>{nodeName}</Link>}
        <nav className="mainnav" aria-label={t.nav.label}>
          {groups.map((group) => (
            <Link key={group.key} to={pagesOf(group)[0]?.to /* shown-ok(route): a path */ ?? '/desk'} aria-current={group === current ? 'page' : undefined}>
              {group.label(t)}
              {group.key === 'desk' ? <WaitingCount waiting={waiting} /> : null}
            </Link>
          ))}
        </nav>
        <div className="appbar-right">
          <select aria-label={t.settings.theme} value={theme} onChange={(event) => setTheme(THEMES.find((one) => one === event.target.value) ?? 'auto')}>
            {THEMES.map((one) => (
              <option key={one} value={one}>{themeLabels[one]}</option>
            ))}
          </select>
          <select aria-label={t.settings.language} value={locale} onChange={(event) => isLocale(event.target.value) && setLocale(event.target.value)}>
            {LOCALES.map((one) => (
              <option key={one} value={one}>{LOCALE_NAMES[one]}</option>
            ))}
          </select>
          <Link className="me-link" to="/settings" activeOptions={{ includeSearch: false }} aria-label={approvals > 0 ? `${t.nav.settings}, ${t.notices.devicesMark(approvals)}` : t.nav.settings} title={t.nav.settings}>
            {me === undefined ? t.nav.settings : <Face label={me.account.label} kind="human" size="sm" />}
            {isReadingApprovals ? <span className="me-count skeleton-count" aria-hidden="true" /> : approvals > 0 ? <span className="me-count" aria-hidden="true">{approvals}</span> : null}
          </Link>
        </div>
        {current === undefined || pagesOf(current).length < 2 ? null : (
          <nav className="subnav" aria-label={t.nav.section(current.label(t))}>
            {pagesOf(current).map((page) => (
              <Link key={page.to /* shown-ok(route): a path */} to={page.to}>
                {page.label(t)}
              </Link>
            ))}
          </nav>
        )}
      </div>
    </header>
  )
}
