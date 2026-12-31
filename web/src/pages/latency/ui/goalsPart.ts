import { onDemand } from '@/shared/lib/loading'

/** The times an operator set: loaded only where there are any. */
export const goalsPart = onDemand(async () => (await import('./Goals')).Goals)
