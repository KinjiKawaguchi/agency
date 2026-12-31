import { lazyPage } from '@/shared/lib/lazyPage'

/** The page of an invitation's link, loaded when it is opened. */
export const ClaimPage = lazyPage(() => import('./ui/ClaimPage').then((page) => ({ default: page.ClaimPage })))
