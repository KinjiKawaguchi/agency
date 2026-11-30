import type { TelemetryReport } from '../../../../bindings/TelemetryReport'
import { at } from '../routes'
import type { Sample } from '../../telemetry/samples'
import type { Transport } from './transport'

export type { TelemetryAnswer } from '../../../../bindings/TelemetryAnswer'
export type { TelemetryReport } from '../../../../bindings/TelemetryReport'
export type { TelemetrySample } from '../../../../bindings/TelemetrySample'

/** The route that carries the report, which is never itself timed. */
export const TELEMETRY_ROUTE = 'POST /api/telemetry'

/** What the node says it took of a report: the numbers, when they are numbers. */
function readReport(raw: unknown): { accepted?: number; dropped?: number } {
  const given = typeof raw === 'object' && raw !== null ? (raw as Record<string, unknown>) : {}
  const count = (value: unknown): { value: number } | undefined => (typeof value === 'number' && Number.isInteger(value) && value >= 0 ? { value } : undefined)
  const [accepted, dropped] = [count(given.accepted), count(given.dropped)]
  return { ...(accepted === undefined ? {} : { accepted: accepted.value }), ...(dropped === undefined ? {} : { dropped: dropped.value }) }
}

export interface TelemetryCalls {
  /** Reports how long the page's calls took (`POST /api/telemetry`, owner only): what the node took and what it dropped, when it says. Sent so that it outlives the page. Never itself timed. */
  reportTelemetry: (samples: readonly Sample[]) => Promise<{ accepted?: number; dropped?: number }>
}

export const telemetryCalls = ({ post }: Transport): TelemetryCalls => ({
  reportTelemetry: (samples) => post<unknown>(at(TELEMETRY_ROUTE), { client: 'web', samples: [...samples] } satisfies TelemetryReport, true).then(readReport),
})
