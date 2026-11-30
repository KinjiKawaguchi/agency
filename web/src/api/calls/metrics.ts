import type { Metrics } from '../metricsApi'
import { readMetrics } from '../metricsAnswers'
import { at } from '../routes'
import { checked, type Transport } from './transport'

export interface MetricsCalls {
  /** What the node measured of its own response times over the last `days` days (1 to 30): owner only (403 for anyone else, which is "nothing to show"), and 404 from a node that does not measure. */
  metrics: (days: number, hourBuckets?: boolean) => Promise<Metrics>
}

export const metricsCalls = ({ get }: Transport): MetricsCalls => ({
  metrics: (days, hourBuckets = false) => get<unknown>(at('GET /api/metrics', {}, { days, hourBuckets: hourBuckets ? 1 : undefined })).then(checked(readMetrics)),
})
