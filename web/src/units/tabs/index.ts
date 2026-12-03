import { lazy, type ComponentType, type LazyExoticComponent } from 'react'
import type { OrgChart } from '../../api/clientApi'
import type { UnitTab } from '../unitTabs'
import { useBudgetAccess } from './budget/useBudgetAccess'
import { useResultsAccess } from './results/useResultsAccess'
import { useTasksAccess } from './tasks/useTasksAccess'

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
}

/**
 * Whether the viewer may have a tab: `loading` while the node has not said, `none` only when it says it will not serve it to them (a tab for the owner only, a capability it
 * does not list), and `unknown` when the read failed for another reason, which keeps the tab and lets it show the failure in its frame.
 */
export type TabAccess = 'loading' | 'available' | 'none' | 'unknown'

export interface TabEntry {
  view: LazyExoticComponent<ComponentType<TabProps>>
  /**
   * What the tab needs of the viewer and the node, said once here and decided by the page: a tab that is `none` is not in the row (nothing is said of it,
   * as the menu does for a page of the owner's), and the address that names it goes to the first tab that is. A hook, given the page's org, chart and unit (an access can depend on the unit: an org reader may read the team budgets of a unit's teams and not the funding), called for every tab in the same order each time; the same
   * reads as the menu's, so a tab asks nothing the page has not. A tab with none is for everyone.
   */
  useAccess?: (props: TabProps) => TabAccess
}

export type TabViews = Partial<Record<UnitTab, TabEntry>>

/**
 * One entry per slice of the org screen, each loaded with the tab it is for (`{ view: lazy(() => import('./tasks/TasksTab')) }`), in a directory of its own beside
 * this file. A tab with no entry is an empty frame, for everyone.
 */
export const TAB_VIEWS: TabViews = {
  state: { view: lazy(() => import('./state/StateTab')) },
  tasks: { view: lazy(() => import('./tasks/TasksTab')), useAccess: useTasksAccess },
  results: { view: lazy(() => import('./results/ResultsTab')), useAccess: useResultsAccess },
  budget: { view: lazy(() => import('./budget/BudgetTab')), useAccess: useBudgetAccess },
  goal: { view: lazy(() => import('./goal/GoalTab')) },
}
