import { lazy, type ComponentType, type LazyExoticComponent } from 'react'
import type { OrgChart } from '@/api/clientApi'
import { askAgain } from '@/shared/lib/loading'
import { lazyPage } from '@/shared/lib/lazyPage'
import { UNIT_TABS, type UnitTab } from '../../model/unitTabs'

/** What a tab of a unit's page is given: the org, its chart (units and members, already read) and the unit whose page it is. */
export interface TabProps {
  org: string
  chart: OrgChart
  /** The unit whose page it is. */
  unit: string
  /** The assignee the address narrows the tasks to (`?assignee=<runtime name>`, `none` for a task nobody holds), for the tab that lists tasks; the others ignore it. */
  assignee?: string | undefined
  /** Puts a choice of assignee in the address (nothing for all), keeping the rest of it. */
  onAssignee?: (assignee: string | undefined) => void
  /** A task the address asks to have open (`?task=<team>/<ref>`) and the page it was opened from, which its way back returns to; for the tab that lists tasks, the others ignore it. */
  opening?: OpeningTask | undefined
}

/** The task to open, by the key the tasks tab knows it by, and the way back to the page that asked for it: its name and what leads there. */
export interface OpeningTask {
  task: string
  back: { label: string; go: () => void }
}

/**
 * Whether the viewer may have a tab: `loading` while the node has not said, `none` only when it says it will not serve it to them (a tab for the owner only, a capability it
 * does not list), and `unknown` when the read failed for another reason, which keeps the tab and lets it show the failure in its frame.
 */
export type TabAccess = 'loading' | 'available' | 'none' | 'unknown'

export interface TabEntry {
  view: ComponentType<TabProps>
  /**
   * What the tab needs of the viewer and the node, said once here and decided by the page: a tab that is `none` is not in the row (nothing is said of it,
   * as the menu does for a page of the owner's), and the address that names it goes to the first tab that is. A hook, given the page's org, chart and unit (an access can depend on the unit: an org
   * reads as the menu's, so a tab asks nothing the page has not. A tab with none is for everyone.
   */
  useAccess?: (props: TabProps) => TabAccess
}

export type TabViews = Partial<Record<UnitTab, TabEntry>>

type TabLoader = () => Promise<{ default: ComponentType<TabProps> }>

/** A tab is the file `<tab>/<Name>Tab.tsx` of this folder, whatever it is called: the tab is the name of its folder, which `UNIT_TABS` says. */
const LOADERS = import.meta.glob('./*/*Tab.tsx') as Record<string, TabLoader>

/** What a tab needs of the viewer is the hook `use<Name>Access` exported by the file `use<Name>Access.ts` beside its view `<Name>Tab.tsx` (none when it has no such file). */
const ACCESS_MODULES = import.meta.glob('./*/use*Access.ts', { eager: true }) as Record<string, Record<string, unknown>>

/** The tab a file belongs to: the name of its folder, when that is a tab of a unit's page. */
export const tabOfFile = (path: string): UnitTab | undefined => UNIT_TABS.find((tab) => tab === path.split('/')[1])

/** The access of the view at `path`: the hook `use<Name>Access` of the file `use<Name>Access.ts` beside `<Name>Tab.tsx`. */
export const accessOfView = (path: string, modules: Record<string, Record<string, unknown>>): TabEntry['useAccess'] => {
  const name = /([^/]+)Tab\.tsx$/.exec(path)?.[1]
  if (name === undefined) return undefined
  const hook = modules[path.replace(/[^/]+$/, `use${name}Access.ts`)]?.[`use${name}Access`]
  return typeof hook === 'function' ? (hook as NonNullable<TabEntry['useAccess']>) : undefined
}

/** The tabs that say in their own place that their files are on the way, or did not come. The file of another one that is lost is the whole page's to say. */
const TELLS_IN_PLACE: ReadonlySet<UnitTab> = new Set(['budget', 'goal'])

const viewOf = (tab: UnitTab, load: TabLoader): ComponentType<TabProps> => (TELLS_IN_PLACE.has(tab) ? lazyPage(load) : lazy(() => askAgain(load)))

/**
 * The view of each tab, found and not listed: one folder of this directory for each slice of the org screen, with its view in `<Name>Tab.tsx` (loaded with the tab it is for) and,
 * when the tab needs something of the viewer, its access in `use<Name>Access.ts`. A new tab is its own folder and edits nothing here. A tab with no folder is an empty frame, for everyone.
 */
export const TAB_VIEWS: TabViews = Object.fromEntries(
  Object.entries(LOADERS).flatMap(([path, load]) => {
    const tab = tabOfFile(path)
    if (tab === undefined) return []
    const useAccess = accessOfView(path, ACCESS_MODULES)
    return [[tab, { view: viewOf(tab, load), ...(useAccess === undefined ? {} : { useAccess }) }] as const]
  }),
)

const HEAD_ACTION_LOADERS = import.meta.glob('./*/*HeadAction.tsx') as Record<string, TabLoader>

/** An action of the unit page's head: drawn as an icon to the right of the tabs, for a viewer who has the tab it belongs to. */
export interface HeadAction {
  tab: UnitTab
  view: LazyExoticComponent<ComponentType<TabProps>>
}

/**
 * The actions of the head, found and not listed, as the tabs are: a file `<tab>/<Name>HeadAction.tsx` whose default export is the action, given what a tab is given. It draws itself
 * only where it may (and nothing before it knows), and a viewer who does not have the tab is not shown it. Their order is the tabs', then the file name.
 */
export const HEAD_ACTIONS: readonly HeadAction[] = Object.entries(HEAD_ACTION_LOADERS)
  .flatMap(([path, load]) => {
    const tab = tabOfFile(path)
    return tab === undefined ? [] : [{ tab, path, view: lazy(() => askAgain(load)) }]
  })
  .sort((a, b) => UNIT_TABS.indexOf(a.tab) - UNIT_TABS.indexOf(b.tab) || a.path.localeCompare(b.path))
  .map(({ tab, view }) => ({ tab, view }))
