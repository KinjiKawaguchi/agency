import { lazyPage } from '@/shared/lib/lazyPage'

/** What was measured, loaded when it is opened. */
export const LatencyPage = lazyPage(() => import('./ui/LatencyPage').then((page) => ({ default: page.LatencyPage })))
