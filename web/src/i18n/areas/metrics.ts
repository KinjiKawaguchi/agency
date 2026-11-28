// The words of the metrics area, loaded by the files that read them (see ../registry.ts).
import { metrics } from '../en/metrics'
import { metrics as jaMetrics } from '../ja/metrics'
import { registerWords } from '../registry'

registerWords('metrics', { en: metrics, ja: jaMetrics })
