import { OUTCOMES_PERIODS } from '../units/tabs/results/useOutcomesAccess'
import { Navigate, Outlet, createRootRoute, createRoute, createRouter, redirect, useRouterState, type RouterHistory } from '@tanstack/react-router'
import { stateOfStep, useSteps, type StepOptions } from './steps'
import { PERIODS } from '../evaluation/periods'
import { DeskPage } from '../desk/DeskPage'
import { AddDeviceNotice } from '../device/AddDeviceNotice'
import { isGuestPage, useStanding } from '../guest/useStanding'
import { Notices } from '../notifications/Notices'
import { SignInExpiredBanner } from '../shared/SignInExpired'
import { Loading, Skeleton } from '../shared/Skeleton'
import { SendingTray } from '../outbox/SendingTray'
import { MainNav } from './MainNav'
import { NodeNoticeLine } from './NodeNoticeLine'
import { ShellTop } from './ShellTop'
import { lazyPage } from './lazyPage'

// The desk is what a person opens first, and what a hosted member has; the other pages, the devices included, are fetched when they are opened.
const SettingsPage = lazyPage(() => import('../settings/SettingsPage').then((page) => ({ default: page.SettingsPage })))
const OverviewPage = lazyPage(() => import('../overview/OverviewPage').then((page) => ({ default: page.OverviewPage })))
const PeoplePage = lazyPage(() => import('../people/PeoplePage').then((page) => ({ default: page.PeoplePage })))
const EvaluationPage = lazyPage(() => import('../evaluation/EvaluationPage').then((page) => ({ default: page.EvaluationPage })))
const OutcomesPage = lazyPage(() => import('../outcomes/OutcomesPage').then((page) => ({ default: page.OutcomesPage })))
const OrgPage = lazyPage(() => import('../units/UnitsPage').then((page) => ({ default: page.UnitsPage })))
const TicketsPage = lazyPage(() => import('../tickets/TicketsPage').then((page) => ({ default: page.TicketsPage })))
const TalkPage = lazyPage(() => import('../talk/TalkPage').then((page) => ({ default: page.TalkPage })))
const ConversationPage = lazyPage(() => import('../talk/ConversationPage').then((page) => ({ default: page.ConversationPage })))
const LivePage = lazyPage(() => import('../live/LivePage').then((page) => ({ default: page.LivePage })))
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
  // The page on screen can still be the one left while the location is already the new one, so it is asked for itself.
  const shown = useRouterState({ select: (state) => state.matches.at(-1)?.pathname ?? state.location.pathname })
  // A page of the owner's would be refused to a guest, so it is not opened: they have the desk and their devices.
  if (standing.status === 'guest' && !isGuestPage(path)) return <Navigate to="/desk" replace />
  // The desk and the devices are the guest's own, so they open at once; the owner's pages wait to learn who is asking.
  const isWaiting = (standing.status === 'loading' || standing.status === 'guest') && !isGuestPage(shown)
  return (
    <div className="shell">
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
      <SendingTray />
    </div>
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

// The address names the org and the unit (`/org/<org>/<unit>`), and the tab is a search parameter; both are read as the page reads them (units/UnitsPage.tsx), which is loaded with the page and not with the first script. `unit`, `team` and `org` as search parameters are the old chart's: an address that has them is sent to the unit's page.
const orgSearch = (search: Record<string, unknown>): { org?: unknown; tab?: unknown; person?: unknown; assignee?: unknown; unit?: unknown; team?: unknown } => search

/** The page address of an old address's org and unit: the unit of a team of the old chart is the unit of the same id. */
const addressOf = (search: { org?: unknown; tab?: unknown; person?: unknown; unit?: unknown; team?: unknown }, unit: string | undefined): { params: { org?: string; unit?: string }; search: { tab?: string; person?: string } } => {
  const tab = nonEmpty(search.tab)
  const person = nonEmpty(search.person)
  return { params: { org: nonEmpty(search.org), unit: unit ?? nonEmpty(search.unit) ?? nonEmpty(search.team) }, search: { ...(tab === undefined ? {} : { tab }), ...(person === undefined ? {} : { person }) } }
}

// One route for the list and for a unit's page, so that opening a unit does not draw the list again (its place in the list is kept).
const orgRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/org/{-$org}/{-$unit}',
  validateSearch: orgSearch,
  beforeLoad: ({ params, search }) => {
    // An old address names the org in the search; one that names no org is sent on by the page, which knows the account's first.
    if (nonEmpty(search.org) === undefined) return
    throw redirect({ to: '/org/{-$org}/{-$unit}', ...addressOf(search, params.unit), replace: true })
  },
  component: function OrgRoute() {
    const { tab, person, assignee, unit: legacyUnit, team: legacyTeam } = orgRoute.useSearch()
    const { org, unit } = orgRoute.useParams()
    return <OrgPage org={org} unit={unit} tab={tab} person={person} assignee={assignee} legacyUnit={nonEmpty(legacyUnit) ?? nonEmpty(legacyTeam)} />
  },
})
// /units/<unit>?org= is an address of the org screen that is kept: it opens the same page.
const unitsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/units/{-$unit}',
  validateSearch: orgSearch,
  beforeLoad: ({ params, search }) => {
    const address = addressOf(search, params.unit)
    // A path with a unit and no org would name the unit as the org: the page, which knows the account's first org, puts it right.
    if (address.params.org === undefined) throw redirect({ to: '/org/{-$org}/{-$unit}', params: { org: undefined, unit: undefined }, search: { ...address.search, ...(address.params.unit === undefined ? {} : { unit: address.params.unit }) }, replace: true })
    throw redirect({ to: '/org/{-$org}/{-$unit}', params: address.params, search: address.search, replace: true })
  },
})
// The address of the former costs page opens the Budget tab of the first org's units: the amounts are there and the subscriptions are in the settings.
const costsRoute = createRoute({ getParentRoute: () => rootRoute, path: '/costs', component: () => <Navigate to="/org/{-$org}/{-$unit}" params={{ org: undefined, unit: undefined }} search={{ tab: 'budget' }} replace /> })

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

const liveRoute = createRoute({ getParentRoute: () => rootRoute, path: '/live', component: LivePage })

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
    const select = (row: string | undefined, options?: StepOptions): void => {
      if (row === undefined && steps.isStep) return steps.back()
      void navigate({ search: row === undefined ? {} : { item: row }, replace: options?.isStep !== true, ...stateOfStep(options) })
    }
    return <SettingsPage org={org} selected={item} onSelect={select} />
  },
})
/** The screen of the devices is the settings row of the browsers and apps that sign: the old address leads there. */
const devicesRoute = createRoute({ getParentRoute: () => rootRoute, path: '/devices', component: () => <Navigate to="/settings" search={{ item: 'browsers' }} replace /> })
/** The members and the change history are rows of the organization section of the settings: the old addresses lead there. */
const oldAddressOfOrgRow = (path: '/members' | '/history', item: 'members' | 'history') => {
  const route = createRoute({
    getParentRoute: () => rootRoute,
    path,
    validateSearch: (search: Record<string, unknown>): { org?: string } => (nonEmpty(search.org) === undefined ? {} : { org: nonEmpty(search.org) }),
    component: function OldAddress() {
      const { org } = route.useSearch()
      return <Navigate to="/settings" search={{ item, ...(org === undefined ? {} : { org }) }} replace />
    },
  })
  return route
}
const membersRoute = oldAddressOfOrgRow('/members', 'members')
const historyRoute = oldAddressOfOrgRow('/history', 'history')

// `/claim/continue` is where the public landing page sends the person after the sign-in; `/claim` itself is the landing page,
// which the node serves as a static file, and which this route stands in for where the node does not (a dev server).
const claimRoute = createRoute({ getParentRoute: () => rootRoute, path: '/claim', component: ClaimPage })
const claimContinueRoute = createRoute({ getParentRoute: () => rootRoute, path: '/claim/continue', component: ClaimPage })

const routeTree = rootRoute.addChildren([indexRoute, claimRoute, claimContinueRoute, deskRoute, settingsRoute, overviewRoute, peopleRoute, orgRoute, unitsRoute, membersRoute, historyRoute, ticketsRoute, talkRoute.addChildren([talkIndexRoute, conversationRoute]), costsRoute, evaluationRoute, liveRoute, outcomesRoute, devicesRoute])

export function createAppRouter(history?: RouterHistory) {
  return createRouter({ routeTree, ...(history === undefined ? {} : { history }) })
}

declare module '@tanstack/react-router' {
  interface Register {
    router: ReturnType<typeof createAppRouter>
  }
}
