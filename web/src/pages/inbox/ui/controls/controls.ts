import { onDemand } from '@/shared/lib/onDemand'

/** The buttons, the search and the kinds over the list. The list does not wait for them: they are asked for once it stands. */
export const controls = onDemand(() => import('./InboxControls'))
