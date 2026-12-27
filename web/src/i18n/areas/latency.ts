// The words of the latency area, loaded by the files that read them (see ../registry.ts).
import { latency } from '../en/latency'
import { latency as jaLatency } from '../ja/latency'
import { registerWords } from '../registry'

registerWords('latency', { en: latency, ja: jaLatency })
