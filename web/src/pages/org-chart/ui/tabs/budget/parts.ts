import { onDemand } from '@/shared/lib/loading'

export const subscriptions = onDemand(() => import('./Subscriptions').then((module) => module.default))
