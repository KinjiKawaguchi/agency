import { lazy, useEffect, type ComponentType } from 'react'
import { lazyPage } from '@/shared/lib/lazyPage'
import { askAgain } from '@/shared/lib/loading'
import type { MenuPagesProps } from '@/widgets/page-rows'

/** The pages of the organization beside its chart, by the name the address gives them (`/org?page=<id>`). */
const PAGES = ['members', 'approvals', 'history', 'plugins', 'recoveryKey'] as const
export type OrgPageId = (typeof PAGES)[number]

/** Whether the address names one of the pages: the address is the viewer's to write, so what it says otherwise names none. */
export const isOrgPage = (value: unknown): value is OrgPageId => PAGES.some((page) => page === value)

/** The page the address names, loaded when it is opened. */
export const OrgPages = lazyPage(() => import('./ui/OrgPages').then((pages) => ({ default: pages.OrgPages })))

/** What stands without the parts below when they cannot be fetched: the chart and the entry of the menu work alone. */
const nothing = () => ({ default: () => null })

/** The way to the other pages, over the chart. */
export const OrgHead = lazy(() => askAgain(() => import('./ui/OrgPages')).then((pages) => ({ default: pages.OrgHead })).catch(nothing))

/** The pages under the entry of the main menu. */
export const OrgMenu = lazy<ComponentType<MenuPagesProps>>(() => askAgain(() => import('./ui/OrgPages')).then((pages) => ({ default: pages.OrgMenu })).catch(nothing))

/** A missing reader means an unreadable count, never an empty list. */
function MissingCount({ onCount }: Parameters<typeof import('./ui/JoinCount').default>[0]) {
  useEffect(() => onCount({ status: 'unreadable' }), [onCount])
  return null
}

export const JoinCount = lazy(() => askAgain(() => import('./ui/JoinCount')).catch(() => ({ default: MissingCount })))
