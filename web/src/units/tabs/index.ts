import { lazy, type ComponentType, type LazyExoticComponent } from 'react'
import type { OrgChart } from '../../api/clientApi'
import { UNIT_TABS, type UnitTab } from '../unitTabs'

/** What a tab of a unit's page is given: the org, its chart (units and members, already read) and the unit whose page it is. */
export interface TabProps {
  org: string
  chart: OrgChart
  unit: string
}

export type TabViews = Partial<Record<UnitTab, LazyExoticComponent<ComponentType<TabProps>>>>

type TabLoader = () => Promise<{ default: ComponentType<TabProps> }>

/** A tab is the file `<tab>/<Name>Tab.tsx` of this folder, whatever it is called: the tab is the name of its folder, which `UNIT_TABS` says. */
const LOADERS = import.meta.glob('./*/*Tab.tsx') as Record<string, TabLoader>

/** The tab a file is the view of: the name of its folder, when that is a tab of a unit's page. */
export const tabOfFile = (path: string): UnitTab | undefined => UNIT_TABS.find((tab) => tab === path.split('/')[1])

/**
 * The view of each tab, found and not listed: one folder of this directory for each slice of the org screen, with its view in `<Name>Tab.tsx`, loaded with the tab it is for. A new tab is
 * its own folder and edits nothing here. A tab with no folder is an empty frame.
 */
export const TAB_VIEWS: TabViews = Object.fromEntries(
  Object.entries(LOADERS).flatMap(([path, load]) => {
    const tab = tabOfFile(path)
    return tab === undefined ? [] : [[tab, lazy(load)] as const]
  }),
)
