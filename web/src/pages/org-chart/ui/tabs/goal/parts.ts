import { onDemand } from '@/shared/lib/loading'

/** What only a press shows on a KPI's card, the line that enters a number and the numbers entered: the tab does not wait for them. */
export const kpiNumbers = onDemand(() => import('./KpiNumbers'))
