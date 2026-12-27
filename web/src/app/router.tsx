import { Suspense } from 'react'
import { Navigate, Outlet, createRootRoute, createRoute, createRouter, redirect, useRouterState, type RouterHistory } from '@tanstack/react-router'
import { stateOfStep, useSteps, type StepOptions } from '../shared/lib/steps'
import { DeskPage } from '@/pages/inbox'
import { AddDeviceNotice } from '../device/AddDeviceNotice'
import { isGuestPage, useStanding } from '../guest/useStanding'
import { Notices } from '../notifications/Notices'
import { LatencyPage } from '../pages/latency'
import { isOrgPage, OrgHead, OrgPages } from '../pages/org-pages'
import { SettingsPage } from '../pages/settings'
import { SignInExpiredBanner } from '../shared/SignInExpired'
import { Loading, Skeleton } from '../shared/Skeleton'
import { TalkWindowProvider } from '../talkwindow/TalkWindowProvider'
import { SidebarProvider } from '../shared/ui/sidebar'
import { useI18n } from '../i18n'
import { useMediaQuery } from '../shared/useMediaQuery'
import { AccountFace } from './AccountEntry'
import { approvalsToSay, EntryCountsProvider, useCountsOfEntries } from './EntryCounts'
import { MainNav, PHONE } from './MainNav'
import { NodeNoticeLine } from './NodeNoticeLine'
import { ShellTop } from './ShellTop'
import { lazyPage } from '../shared/lib/lazyPage'
import { useMenuFold } from './useMenuFold'

// Every page is fetched apart from the first script: the inbox ahead of its opening (inboxAhead.ts), as it is what a person opens first, and the others when they are opened.
const OrgPage = lazyPage(() => import('../units/UnitsPage').then((page) => ({ default: page.UnitsPage })))
const TalkPage = lazyPage(() => import('../talk/TalkPage').then((page) => ({ default: page.TalkPage })))
const ConversationPage = lazyPage(() => import('../talk/ConversationPage').then((page) => ({ default: page.ConversationPage })))
const ClaimPage = lazyPage(() => import('../claim/ClaimPage').then((page) => ({ default: page.ClaimPage })))

/** The claim page is a person's first page, before there is anything of the app for them: it has none of the app's bar and notices. */
const isClaimPath = (path: string): boolean => path === '/claim' || path.startsWith('/claim/')

function Shell() {
  const path = useRouterState({ select: (state) => state.location.pathname })
  return isClaimPath(path) ? (
    <Outlet />
  ) : (
    <AppShell path={path} />
  )
}

function AppShell({ path }: { path: string }) {
  const standing = useStanding()
  const [isMenuOpen, openMenu] = useMenuFold()
  // The page on screen can still be the one left while the location is already the new one, so it is asked for itself.
  const shown = useRouterState({ select: (state) => state.matches.at(-1)?.pathname ?? state.location.pathname })
  // A page of the owner's would be refused to a guest, so it is not opened: they have the desk and their devices.
  if (standing.status === 'guest' && !isGuestPage(path)) return <Navigate to="/desk" replace />
  // The desk and the devices are the guest's own, so they open at once; the owner's pages wait to learn who is asking.
  const isWaiting = (standing.status === 'loading' || standing.status === 'guest') && !isGuestPage(shown)
  return (
    <TalkWindowProvider>
      <EntryCountsProvider>
        <SidebarProvider open={isMenuOpen} onOpenChange={openMenu}>
          <MainNav />
          <div className="shell-body">
            <NodeNoticeLine />
            <ShellTop />
            <Notices />
            <main className="page">
              <SignInExpiredBanner />
              <AddDeviceNotice />
              {isWaiting ? (
                <Loading>
                  <Skeleton kind="title" />
                  <Skeleton />
                </Loading>
              ) : (
                <Outlet />
              )}
            </main>
          </div>
        </SidebarProvider>
      </EntryCountsProvider>
    </TalkWindowProvider>
  )
}

const rootRoute = createRootRoute({ component: Shell })

const indexRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/',
  beforeLoad: () => {
    throw redirect({ to: '/desk', replace: true })
  },
})

const deskRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/desk',
  validateSearch: (search: Record<string, unknown>): { item?: string } => ({
    ...(typeof search.item === 'string' && search.item !== '' ? { item: search.item } : {}),
  }),
  component: function DeskRoute() {
    const { item } = deskRoute.useSearch()
    const navigate = deskRoute.useNavigate()
    const steps = useSteps()
    const select = (key: string | undefined, options?: StepOptions): void => {
      if (key === undefined && steps.isStep) return steps.back()
      void navigate({ search: (previous) => ({ ...previous, item: key }), replace: options?.isStep !== true, ...stateOfStep(options) })
    }
    return <DeskPage selected={item} onSelect={select} />
  },
})

const nonEmpty = (value: unknown): string | undefined => (typeof value === 'string' && value !== '' ? value : undefined)

// The address names the org and the unit (`/org/<org>/<unit>`), and the tab is a search parameter, or it names one of the pages beside the chart (`?page=`), with the org it begins with (`?org=`); all are read as the page reads them (units/UnitsPage.tsx), which is loaded with the page and not with the first script.
const orgSearch = (search: Record<string, unknown>): { tab?: unknown; person?: unknown; assignee?: unknown; task?: unknown; heldBy?: unknown; via?: unknown; page?: unknown; org?: unknown } => search

// One route for the list and for a unit's page, so that opening a unit does not draw the list again (its place in the list is kept).
const orgRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/org/{-$org}/{-$unit}',
  validateSearch: orgSearch,
  component: function OrgRoute() {
    const { tab, person, assignee, task, heldBy, via, page, org: orgOfPage } = orgRoute.useSearch()
    const { org, unit } = orgRoute.useParams()
    // On a phone a unit or a person is a screen of its own, with its own way back.
    const isAlone = useMediaQuery(PHONE) && (unit !== undefined || nonEmpty(person) !== undefined)
    const chart = (
      <>
        {isAlone ? null : (
          <Suspense fallback={null}>
            <OrgHead />
          </Suspense>
        )}
        <OrgPage org={org} unit={unit} tab={tab} person={person} assignee={assignee} task={task} heldBy={heldBy} via={via} />
      </>
    )
    if (!isOrgPage(page)) return chart
    return (
      <OrgPages page={page} org={nonEmpty(orgOfPage) ?? org}>
        {chart}
      </OrgPages>
    )
  },
})

const talkRoute = createRoute({ getParentRoute: () => rootRoute, path: '/talk', component: TalkPage })
/** The list alone: what stands beside it is chosen by the conversation route below, so the list keeps what was typed in its search as a conversation is opened. */
const talkIndexRoute = createRoute({ getParentRoute: () => talkRoute, path: '/' })

const conversationRoute = createRoute({
  getParentRoute: () => talkRoute,
  path: '$org/$team/$talkWith',
  component: function ConversationRoute() {
    const { org, team, talkWith } = conversationRoute.useParams()
    return <ConversationPage org={org} team={team} talkWith={talkWith} />
  },
})

const settingsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/settings',
  validateSearch: (search: Record<string, unknown>): { item?: string; org?: string } => ({
    ...(typeof search.item === 'string' && search.item !== '' ? { item: search.item } : {}),
    ...(nonEmpty(search.org) === undefined ? {} : { org: nonEmpty(search.org) }),
  }),
  component: function SettingsRoute() {
    const { item, org } = settingsRoute.useSearch()
    const navigate = settingsRoute.useNavigate()
    const steps = useSteps()
    const { t } = useI18n()
    const counts = useCountsOfEntries()
    // An address of the settings that names what stands elsewhere opens it there: the node's speeds, and the pages of the organization.
    if (item === 'speed') return <Navigate to="/latency" replace />
    if (isOrgPage(item)) return <Navigate to="/org/{-$org}/{-$unit}" search={{ page: item, org }} replace />
    const select = (row: string | undefined, options?: StepOptions): void => {
      if (row === undefined && steps.isStep) return steps.back()
      void navigate({ search: row === undefined ? {} : { item: row }, replace: options?.isStep !== true, ...stateOfStep(options) })
    }
    return <SettingsPage org={org} selected={item} approvals={approvalsToSay(counts, t)} account={<AccountFace />} onSelect={select} />
  },
})
const latencyRoute = createRoute({ getParentRoute: () => rootRoute, path: '/latency', component: LatencyPage })

/** The screen of the devices is the settings page of the browsers and apps that sign: the app's own notices open this address, which leads there. */
const devicesRoute = createRoute({ getParentRoute: () => rootRoute, path: '/devices', component: () => <Navigate to="/settings" search={{ item: 'browsers' }} replace /> })

// `/claim/continue` is where the public landing page sends the person after the sign-in; `/claim` itself is the landing page,
// which the node serves as a static file, and which this route stands in for where the node does not (a dev server).
const claimRoute = createRoute({ getParentRoute: () => rootRoute, path: '/claim', component: ClaimPage })
const claimContinueRoute = createRoute({ getParentRoute: () => rootRoute, path: '/claim/continue', component: ClaimPage })

const routeTree = rootRoute.addChildren([indexRoute, claimRoute, claimContinueRoute, deskRoute, settingsRoute, orgRoute, talkRoute.addChildren([talkIndexRoute, conversationRoute]), devicesRoute, latencyRoute])

export function createAppRouter(history?: RouterHistory) {
  return createRouter({ routeTree, ...(history === undefined ? {} : { history }) })
}

declare module '@tanstack/react-router' {
  interface Register {
    router: ReturnType<typeof createAppRouter>
  }
}
