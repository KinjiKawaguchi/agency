import type { Metrics } from '../metricsApi'
import { at } from '../routes'
import { checked, type Transport } from './transport'

export interface MetricsCalls {
  /** What the node measured of its own response times over the last `days` days (1 to 30): owner only (403 for anyone else, which is "nothing to show"), and 404 from a node that does not measure. */
  metrics: (days: number, hourBuckets?: boolean) => Promise<Metrics>
}

// The readers of a screen that loads on demand are fetched with it, not with the script every page loads: nothing reads an answer before the screen is asked for.
export const metricsCalls = ({ get }: Transport): MetricsCalls => ({
  metrics: async (days, hourBuckets = false) => {
    const raw = await get<unknown>(at('GET /api/metrics', {}, { days, hourBuckets: hourBuckets ? 1 : undefined }))
    return checked((await import('../metricsAnswers')).readMetrics)(raw)
  },
})
