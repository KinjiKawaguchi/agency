import { onDemand } from '@/shared/lib/onDemand'

// What the two menus show is not in view when the inbox opens, so its files are not among those the inbox waits for.
export const filterTree = onDemand(() => import('./FilterTree').then((module) => module.FilterTree))
export const sortChoice = onDemand(() => import('./SortChoice').then((module) => module.SortChoice))
