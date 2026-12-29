import { onDemand } from './lib/loading'

/** What opens at the ⓘ of a part's heading, in a file of its own: no page waits for what is read only by who asks. */
export const partInfo = onDemand(() => import('./ui/info'))
