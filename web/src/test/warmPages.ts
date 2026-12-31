// A page that loads on demand is imported the first time a test draws it, and that import (a transform and a run of the page's whole tree of files) takes a second on a quiet machine and
// several on a busy one, inside whatever wait the test is making. A test file that draws such a page imports it in a `beforeAll` instead, where the time belongs to the hook and no
// wait of a test counts it.

const TAB_VIEWS = import.meta.glob('../pages/org-chart/ui/tabs/*/*Tab.tsx')

/**
 * The loaders of the tab views a file draws, by the name of the tab's directory (`tasks`); every loader when it names none. Each tab view brings its own tree of files, and a file that
 * draws one tab has no use for the others: that much less to transform in a hook that all the workers of a run begin at once.
 */
export function tabLoadersOf<Loader>(views: Readonly<Record<string, Loader>>, tabs?: readonly string[]): Loader[] {
  return Object.entries(views).filter(([path]) => tabs === undefined || tabs.some((tab) => path.includes(`/tabs/${tab}/`))).map(([, load]) => load)
}

/** The unit page and what it draws on demand: the page of a person and the tasks they hold, the page of a seat, the levels of a place, the versions under a tree, and the views of the tabs the file draws (all of them when it names none).
 * Called in a function, `beforeAll(() => warmUnitPages())`: given as it is, vitest hands the hook its suite as `tabs`, and reads the parameter as a fixture. */
export async function warmUnitPages(tabs?: readonly string[]): Promise<void> {
  const taskParts = tabs === undefined || tabs.includes('tasks') ? [import('../pages/org-chart/ui/tabs/tasks/parts').then((parts) => parts.loadTaskParts())] : []
  const goalParts = tabs === undefined || tabs.includes('goal') ? [import('../pages/org-chart/ui/tabs/goal/parts').then((parts) => parts.kpiNumbers.load())] : []
  await Promise.all([import('../pages/org-chart/ui/UnitsPage'), import('../pages/org-chart/ui/person/PersonPage'), import('../pages/org-chart/ui/person/HeldTasks'), import('../pages/org-chart/ui/person/PlanPart'), import('../pages/org-chart/ui/SeatPage'), import('../pages/org-chart/ui/place/PlaceLevels'), import('../pages/org-chart/ui/convergence/OrgConvergence'), ...tabLoadersOf(TAB_VIEWS, tabs).map((load) => load()), ...taskParts, ...goalParts])
}

/** What the talk page and a conversation draw. The page's index gives its pages lazily, so it is their parts that are imported here. */
export async function warmTalkPages(): Promise<void> {
  await Promise.all([import('@/features/conversation-list'), import('@/features/conversation')])
}

const INBOX_CONTROLS = import.meta.glob<{ controls: { load: () => Promise<unknown> } }>('../pages/inbox/ui/list/controls/controls.ts')

type Part = { load: () => Promise<unknown> }
const HANDLED = import.meta.glob<{ decisionRows: Part }>('../pages/inbox/ui/list/RecentDecisions.tsx')
const RUN = import.meta.glob<{ runScreen: Part }>('../pages/inbox/ui/run/parts.ts')
const SIGN_WORDS = import.meta.glob<{ signWords: Part }>('../pages/inbox/ui/list/InboxList.tsx')
const OPEN_REQUEST = import.meta.glob<{ deskDocument: Part; openRequest: Part; signDetail: Part }>('../pages/inbox/ui/request/parts.ts')
const DOCUMENT_PARTS = import.meta.glob<{ decidedDetail: Part }>('../pages/inbox/ui/request/documentParts.ts')

/** The inbox, with the controls over its list and what opens beside it: a request, a decision made, a change to sign. A file that draws the app at `/desk`, where it opens when no path is given, warms it. */
export async function warmInbox(): Promise<void> {
  await (await import('../pages/inbox')).fetchInbox()
  await Promise.all([
    ...Object.values(INBOX_CONTROLS).map(async (open) => (await open()).controls.load()),
    ...Object.values(HANDLED).map(async (open) => (await open()).decisionRows.load()),
    ...Object.values(RUN).map(async (open) => (await open()).runScreen.load()),
    ...Object.values(SIGN_WORDS).map(async (open) => (await open()).signWords.load()),
    ...Object.values(OPEN_REQUEST).map(async (open) => {
      const { deskDocument, openRequest, signDetail } = await open()
      await Promise.all([deskDocument.load(), openRequest.load(), signDetail.load()])
    }),
    ...Object.values(DOCUMENT_PARTS).map(async (open) => {
      await (await open()).decidedDetail.load()
    }),
  ])
}

/** The settings, for a file that opens them in the app. */
export async function warmSettings(): Promise<void> {
  await import('../pages/settings/ui/SettingsPage')
}
