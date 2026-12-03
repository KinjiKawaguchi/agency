import { lazy, type ComponentType, type LazyExoticComponent } from 'react'
import type { OrgChart } from '../../api/clientApi'
import type { UnitTab } from '../unitTabs'

/** What a tab of a unit's page is given: the org, its chart (units and members, already read) and the unit whose page it is. */
export interface TabProps {
  org: string
  chart: OrgChart
  unit: string
  /** The assignee the address narrows the tasks to (`?assignee=<runtime name>`, `none` for a task nobody holds), for the tab that lists tasks; the others ignore it. */
  assignee?: string | undefined
  /** Puts a choice of assignee in the address (nothing for all), keeping the rest of it. */
  onAssignee?: (assignee: string | undefined) => void
}

export type TabViews = Partial<Record<UnitTab, LazyExoticComponent<ComponentType<TabProps>>>>

/**
 * The view of each tab, one entry per slice of the org screen, each loaded with the tab it is for (`lazy(() => import('./state/StateTab'))`), in a directory of
 * its own beside this file. A tab with no entry is an empty frame.
 */
export const TAB_VIEWS: TabViews = {
  state: lazy(() => import('./state/StateTab')),
  tasks: lazy(() => import('./tasks/TasksTab')),
  results: lazy(() => import('./results/ResultsTab')),
  budget: lazy(() => import('./budget/BudgetTab')),
  goal: lazy(() => import('./goal/GoalTab')),
}
