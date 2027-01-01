import { Suspense } from 'react'
import { useQueryClient } from '@tanstack/react-query'
import { Navigate, Outlet, createRootRoute, createRoute, createRouter, redirect, useRouterState, type RouterHistory } from '@tanstack/react-router'
import { stateOfStep, useSteps, type StepOptions } from '../shared/lib/steps'
// Every page is fetched apart from the first script: the inbox ahead of its opening (inboxAhead.ts), as it is what a person opens first, and the others when they are opened.
import { ClaimPage } from '@/pages/claim'
import { DeskPage, RequestSide } from '@/pages/inbox'
import { ConversationPage, TalkPage } from '@/pages/talk'
import { AddDeviceNotice } from './AddDeviceNotice'
import { isGuestPage, useStanding } from '@/entities/viewer'
import { LateNotices } from '../notifications/LateNotices'
import { LatencyPage } from '../pages/latency'
import { isOrgPage, OrgHead, OrgPages } from '../pages/org-pages'
import { SettingsPage } from '../pages/settings'
import { lazyPage } from '../shared/lib/lazyPage'
import { SignInExpiredBanner } from '../shared/SignInExpired'
import { Loading, Skeleton } from '../shared/Skeleton'
import { TalkWindowProvider } from '@/widgets/talk-window'
import { SidebarProvider } from '../shared/ui/sidebar'
import { ReadFailed } from '../shared/ui/read-failed'
import { useSaysHere } from '../shared/saidByPage'
import { useI18n } from '../i18n'
import { useMediaQuery } from '../shared/useMediaQuery'
import { AccountFace } from './AccountEntry'
import { approvalsToSay, EntryCountsProvider, useCountsOfEntries } from './EntryCounts'
import { MainNav, PHONE } from './MainNav'
import { NodeNoticeLine } from './NodeNoticeLine'
import { useNodeNotice } from './nodeNotice'
import { OneAccount } from './OneAccount'
import { PageFailed } from './PageFailed'
import { isClaimPath } from './readAhead'
import { ShellTop } from './ShellTop'
import { NativeBadge } from './native/NativeBadge'
import { useMenuFold } from './useMenuFold'
import { UnitsPage as OrgPage } from '@/pages/org-chart'

function Shell() {
  const path = useRouterState({ select: (state) => state.location.pathname })
  return isClaimPath(path) ? (
    <Outlet />
  ) : (
    <OneAccount>
      <AppShell path={path} />
    </OneAccount>
  )
}

function AppShell({ path }: { path: string }) {
  const standing = useStanding()
  const [isMenuOpen, openMenu] = useMenuFold()
  // The page on screen can still be the one left while the location is already the new one, so it is asked for itself.
  const shown = useRouterState({ select: (state) => state.matches.at(-1)?.pathname ?? state.location.pathname })
  // Read the same match as the outlet. During navigation the address can already name another page.
  const request = useRouterState({ select: (state) => state.matches.at(-1)?.search.request })
  // A page of the owner's would be refused to a guest, so it is not opened: they have the desk and their devices.
  if (standing.status === 'guest' && !isGuestPage(path)) return <Navigate to="/desk" replace />
  // The desk and the devices are the guest's own, so they open at once; the owner's pages wait to learn who is asking.
  const isWaiting = (standing.status === 'loading' || standing.status === 'guest') && !isGuestPage(shown)
  const noViewer = standing.status === 'loading' || standing.status === 'unknown'
  const canShowOfflinePage = noViewer && shown !== '/desk' && shown !== '/desk/'
  return (
    <TalkWindowProvider>
      <NativeBadge />
      <EntryCountsProvider>
        <SidebarProvider open={isMenuOpen} onOpenChange={openMenu}>
          <ShellPage isWaiting={isWaiting} canShowOfflinePage={canShowOfflinePage} />
          {isWaiting || shown === '/desk' || shown === '/desk/' || typeof request !== 'string' || request === '' ? null : <RequestSide key={request} selected={request} />}
        </SidebarProvider>
      </EntryCountsProvider>
    </TalkWindowProvider>
  )
}

function ShellPage({ isWaiting, canShowOfflinePage }: { isWaiting: boolean; canShowOfflinePage: boolean }) {
  const notice = useNodeNotice()
  const queryClient = useQueryClient()
  const showsOfflinePage = canShowOfflinePage && notice?.kind === 'offline'
  useSaysHere('node', showsOfflinePage)
  return (
    <>
      <MainNav isOffline={notice?.kind === 'offline'} />
      <div className="shell-body">
        <NodeNoticeLine notice={notice} />
        <ShellTop />
        <LateNotices />
        <main className="page" data-cold-offline={showsOfflinePage || undefined}>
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
          {showsOfflinePage ? <ReadFailed className="shell-offline" onRetry={() => void queryClient.refetchQueries({ type: 'active' })} /> : null}
        </main>
      </div>
    </>
  )
}

const rootRoute = createRootRoute({ component: Shell, validateSearch: (search): { request?: unknown } => search })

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

// The address names the org and the unit (`/org/<org>/<unit>`), and the tab is a search parameter, or it names one of the pages beside the chart (`?page=`), with the org it begins with (`?org=`); all are read as the page reads them (pages/org-chart/ui/UnitsPage.tsx), which is loaded with the page and not with the first script.
const orgSearch = (search: Record<string, unknown>): { tab?: unknown; person?: unknown; seat?: unknown; settings?: unknown; assignee?: unknown; task?: unknown; heldBy?: unknown; via?: unknown; page?: unknown; org?: unknown } => search

// One route for the list and for a unit's page, so that opening a unit does not draw the list again (its place in the list is kept).
const orgRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/org/{-$org}/{-$unit}',
  validateSearch: orgSearch,
  component: function OrgRoute() {
    const { tab, person, seat, settings, assignee, task, heldBy, via, page, org: orgOfPage } = orgRoute.useSearch()
    const { org, unit } = orgRoute.useParams()
    // On a phone a unit, a person or a seat is a screen of its own, with its own way back.
    const isPhone = useMediaQuery(PHONE)
    const isAlone = isPhone && (unit !== undefined || nonEmpty(person) !== undefined || nonEmpty(seat) !== undefined || settings === true)
    const head = isAlone ? null : (
      <Suspense fallback={null}>
        <OrgHead account={isPhone ? <AccountFace /> : null} />
      </Suspense>
    )
    const chart = <OrgPage head={head} org={org} unit={unit} tab={tab} person={person} seat={seat} settings={settings} assignee={assignee} task={task} heldBy={heldBy} via={via} />
    if (!isOrgPage(page)) return chart
    return (
      <OrgPages page={page} org={nonEmpty(orgOfPage) ?? org}>
        {chart}
      </OrgPages>
    )
  },
})

const talkRoute = createRoute({ getParentRoute: () => rootRoute, path: '/talk', component: () => <TalkPage account={<AccountFace />} /> })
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

const UnknownAddress = lazyPage(() => import('./UnknownAddress').then((page) => ({ default: page.UnknownAddress })))

export function createAppRouter(history?: RouterHistory) {
  return createRouter({ routeTree, defaultErrorComponent: PageFailed, defaultNotFoundComponent: () => <UnknownAddress />, ...(history === undefined ? {} : { history }) })
}

declare module '@tanstack/react-router' {
  interface Register {
    router: ReturnType<typeof createAppRouter>
  }
}
