import { lazyPage } from '@/shared/lib/lazyPage'

/** The organization's tree of units and the page that is open, loaded when it is opened. */
export const UnitsPage = lazyPage(() => import('./ui/UnitsPage').then((page) => ({ default: page.UnitsPage })))
