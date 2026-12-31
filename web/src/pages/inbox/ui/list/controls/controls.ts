import { onDemand } from '@/shared/lib/loading'

/** The way to start one by one, the search, the kinds and the two menus over the list. The list does not wait for them: they are asked for once it stands. */
export const controls = onDemand(() => import('./InboxControls'))
