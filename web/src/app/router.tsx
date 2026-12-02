import { OUTCOMES_PERIODS } from '../outcomes/useOutcomesAccess'
import { Navigate, Outlet, createRootRoute, createRoute, createRouter, redirect, useRouterState, type RouterHistory } from '@tanstack/react-router'
import { stateOfStep, useSteps, type StepOptions } from './steps'
import { PERIODS } from '../evaluation/periods'
import { DeskPage } from '../desk/DeskPage'
import { ClaimPage } from '../claim/ClaimPage'
import { AddDeviceNotice } from '../device/AddDeviceNotice'
import { isGuestPage, useStanding } from '../guest/useStanding'
import { Notices } from '../notifications/Notices'
import { SignInExpiredBanner } from '../shared/SignInExpired'
import { Loading, Skeleton } from '../shared/Skeleton'
import { SendingTray } from '../outbox/SendingTray'
import { AppBar } from './AppBar'
import { lazyPage } from './lazyPage'

// The desk is what a person opens first, and what a hosted member has; the other pages, the devices included, are fetched when they are opened.
const SettingsPage = lazyPage(() => import('../settings/SettingsPage').then((page) => ({ default: page.SettingsPage })))
const OverviewPage = lazyPage(() => import('../overview/OverviewPage').then((page) => ({ default: page.OverviewPage })))
const PeoplePage = lazyPage(() => import('../people/PeoplePage').then((page) => ({ default: page.PeoplePage })))
const OrgChartPage = lazyPage(() => import('../org/OrgChartPage').then((page) => ({ default: page.OrgChartPage })))
const CostsPage = lazyPage(() => import('../costs/CostsPage').then((page) => ({ default: page.CostsPage })))
const EvaluationPage = lazyPage(() => import('../evaluation/EvaluationPage').then((page) => ({ default: page.EvaluationPage })))
const OutcomesPage = lazyPage(() => import('../outcomes/OutcomesPage').then((page) => ({ default: page.OutcomesPage })))
const MembersPage = lazyPage(() => import('../members/MembersPage').then((page) => ({ default: page.MembersPage })))
const HistoryPage = lazyPage(() => import('../history/HistoryPage').then((page) => ({ default: page.HistoryPage })))
const UnitsPage = lazyPage(() => import('../units/UnitsPage').then((page) => ({ default: page.UnitsPage })))
const TicketsPage = lazyPage(() => import('../tickets/TicketsPage').then((page) => ({ default: page.TicketsPage })))
const TalkPage = lazyPage(() => import('../talk/TalkPage').then((page) => ({ default: page.TalkPage })))
const ConversationPage = lazyPage(() => import('../talk/ConversationPage').then((page) => ({ default: page.ConversationPage })))
const LivePage = lazyPage(() => import('../live/LivePage').then((page) => ({ default: page.LivePage })))

/** The claim page is a person's first page, before there is anything of the app for them: it has none of the app's bar and notices. */
const isClaimPath = (path: string): boolean => path === '/claim' || path.startsWith('/claim/')

function Shell() {
  const path = useRouterState({ select: (state) => state.location.pathname })
  return isClaimPath(path) ? (
    <main className="page">
      <Outlet />
    </main>
  ) : (
    <AppShell path={path} />
  )
}

function AppShell({ path }: { path: string }) {
  const standing = useStanding()
  // The page on screen can still be the one left while the location is already the new one, so it is asked for itself.
  const shown = useRouterState({ select: (state) => state.matches.at(-1)?.pathname ?? state.location.pathname })
  // A page of the owner's would be refused to a guest, so it is not opened: they have the desk and their devices.
  if (standing.status === 'guest' && !isGuestPage(path)) return <Navigate to="/desk" replace />
  // The desk and the devices are the guest's own, so they open at once; the owner's pages wait to learn who is asking.
  const isWaiting = (standing.status === 'loading' || standing.status === 'guest') && !isGuestPage(shown)
  return (
    <>
      <AppBar />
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
      <SendingTray />
    </>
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
  validateSearch: (search: Record<string, unknown>): { item?: string; team?: string } => ({
    ...(typeof search.item === 'string' && search.item !== '' ? { item: search.item } : {}),
    ...(typeof search.team === 'string' && search.team !== '' ? { team: search.team } : {}),
  }),
  component: function DeskRoute() {
    const { item, team } = deskRoute.useSearch()
    const navigate = deskRoute.useNavigate()
    const steps = useSteps()
    const select = (key: string | undefined, options?: StepOptions): void => {
      if (key === undefined && steps.isStep) return steps.back()
      void navigate({ search: (previous) => ({ ...previous, item: key }), replace: options?.isStep !== true, ...stateOfStep(options) })
    }
    return <DeskPage selected={item} team={team} onSelect={select} />
  },
})

const overviewRoute = createRoute({ getParentRoute: () => rootRoute, path: '/overview', component: OverviewPage })

const peopleRoute = createRoute({ getParentRoute: () => rootRoute, path: '/people', component: PeoplePage })
const nonEmpty = (value: unknown): string | undefined => (typeof value === 'string' && value !== '' ? value : undefined)

const orgRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/org',
  validateSearch: (search: Record<string, unknown>): { org?: string; unit?: string; team?: string } => ({
    ...(nonEmpty(search.org) === undefined ? {} : { org: nonEmpty(search.org) }),
    ...(nonEmpty(search.unit) === undefined ? {} : { unit: nonEmpty(search.unit) }),
    ...(nonEmpty(search.team) === undefined ? {} : { team: nonEmpty(search.team) }),
  }),
  component: function OrgRoute() {
    const { org, unit, team } = orgRoute.useSearch()
    return <OrgChartPage org={org} unit={unit} team={team} />
  },
})
// The tab is read as the page's own (units/unitTabs.ts), which is loaded with the page, not with the first script.
const unitsSearch = (search: Record<string, unknown>): { org?: string; tab?: string } => ({
  ...(nonEmpty(search.org) === undefined ? {} : { org: nonEmpty(search.org) }),
  ...(nonEmpty(search.tab) === undefined ? {} : { tab: nonEmpty(search.tab) }),
})
// One route for the list and for a unit's page, so that opening a unit does not draw the list again (its place in the list is kept).
const unitsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/units/{-$unit}',
  validateSearch: unitsSearch,
  component: function UnitsRoute() {
    const { org, tab } = unitsRoute.useSearch()
    const { unit } = unitsRoute.useParams()
    return <UnitsPage org={org} unit={unit} tab={tab} />
  },
})
const costsRoute = createRoute({ getParentRoute: () => rootRoute, path: '/costs', component: CostsPage })

const evaluationRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/evaluation',
  validateSearch: (search: Record<string, unknown>): { org?: string; days?: number } => ({
    ...(nonEmpty(search.org) === undefined ? {} : { org: nonEmpty(search.org) }),
    ...(PERIODS.find((one) => one === Number(search.days)) === undefined ? {} : { days: Number(search.days) }),
  }),
  component: function EvaluationRoute() {
    const { org, days } = evaluationRoute.useSearch()
    const navigate = evaluationRoute.useNavigate()
    return <EvaluationPage org={org} days={days} onChange={(next) => void navigate({ search: next, replace: true })} />
  },
})

const outcomesRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/outcomes',
  validateSearch: (search: Record<string, unknown>): { org?: string; days?: number } => ({
    ...(nonEmpty(search.org) === undefined ? {} : { org: nonEmpty(search.org) }),
    ...(OUTCOMES_PERIODS.find((one) => one === Number(search.days)) === undefined ? {} : { days: Number(search.days) }),
  }),
  component: function OutcomesRoute() {
    const { org, days } = outcomesRoute.useSearch()
    const navigate = outcomesRoute.useNavigate()
    return <OutcomesPage org={org} days={days} onChange={(next) => void navigate({ search: next, replace: true })} />
  },
})

const membersRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/members',
  validateSearch: (search: Record<string, unknown>): { org?: string } => (nonEmpty(search.org) === undefined ? {} : { org: nonEmpty(search.org) }),
  component: function MembersRoute() {
    const { org } = membersRoute.useSearch()
    const navigate = membersRoute.useNavigate()
    return <MembersPage org={org} onChange={(next) => void navigate({ search: { org: next }, replace: true })} />
  },
})

const historyRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/history',
  validateSearch: (search: Record<string, unknown>): { org?: string } => (nonEmpty(search.org) === undefined ? {} : { org: nonEmpty(search.org) }),
  component: function HistoryRoute() {
    const { org } = historyRoute.useSearch()
    const navigate = historyRoute.useNavigate()
    return <HistoryPage org={org} onChange={(next) => void navigate({ search: { org: next }, replace: true })} />
  },
})

const ticketsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/tickets',
  validateSearch: (search: Record<string, unknown>): { org?: string } => (nonEmpty(search.org) === undefined ? {} : { org: nonEmpty(search.org) }),
  component: function TicketsRoute() {
    const { org } = ticketsRoute.useSearch()
    const navigate = ticketsRoute.useNavigate()
    return <TicketsPage org={org} onChange={(next) => void navigate({ search: { org: next }, replace: true })} />
  },
})

const talkRoute = createRoute({ getParentRoute: () => rootRoute, path: '/talk', component: TalkPage })

const conversationRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/talk/$org/$team/$talkWith',
  component: function ConversationRoute() {
    const { org, team, talkWith } = conversationRoute.useParams()
    return <ConversationPage org={org} team={team} talkWith={talkWith} />
  },
})

const liveRoute = createRoute({ getParentRoute: () => rootRoute, path: '/live', component: LivePage })

const settingsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/settings',
  validateSearch: (search: Record<string, unknown>): { item?: string } => ({ ...(typeof search.item === 'string' && search.item !== '' ? { item: search.item } : {}) }),
  component: function SettingsRoute() {
    const { item } = settingsRoute.useSearch()
    const navigate = settingsRoute.useNavigate()
    const steps = useSteps()
    const select = (row: string | undefined, options?: StepOptions): void => {
      if (row === undefined && steps.isStep) return steps.back()
      void navigate({ search: row === undefined ? {} : { item: row }, replace: options?.isStep !== true, ...stateOfStep(options) })
    }
    return <SettingsPage selected={item} onSelect={select} />
  },
})
/** The screen of the devices is the settings row of the browsers and apps that sign: the old address leads there. */
const devicesRoute = createRoute({ getParentRoute: () => rootRoute, path: '/devices', component: () => <Navigate to="/settings" search={{ item: 'browsers' }} replace /> })

// `/claim/continue` is where the public landing page sends the person after the sign-in; `/claim` itself is the landing page,
// which the node serves as a static file, and which this route stands in for where the node does not (a dev server).
const claimRoute = createRoute({ getParentRoute: () => rootRoute, path: '/claim', component: ClaimPage })
const claimContinueRoute = createRoute({ getParentRoute: () => rootRoute, path: '/claim/continue', component: ClaimPage })

const routeTree = rootRoute.addChildren([indexRoute, claimRoute, claimContinueRoute, deskRoute, settingsRoute, overviewRoute, peopleRoute, orgRoute, unitsRoute, membersRoute, historyRoute, ticketsRoute, talkRoute, conversationRoute, costsRoute, evaluationRoute, liveRoute, outcomesRoute, devicesRoute])

export function createAppRouter(history?: RouterHistory) {
  return createRouter({ routeTree, ...(history === undefined ? {} : { history }) })
}

declare module '@tanstack/react-router' {
  interface Register {
    router: ReturnType<typeof createAppRouter>
  }
}
