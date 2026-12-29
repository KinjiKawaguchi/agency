import { onDemand } from '@/shared/lib/loading'

/** Load headings and row labels together so that a group opens with every time in place. */
export const groups = onDemand(() => import('./RequestGroup'))
