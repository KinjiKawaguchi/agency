import type { NumberEntry, NumberInput, Outcomes, Readings } from '../outcomesApi'
import { readNumberEntry, readNumberHistory, readOutcomes, readReadings } from '../outcomesAnswers'
import { at } from '../routes'
import { checked, type Transport } from './transport'

export interface OutcomesCalls {
  /** The numbers of the org's KPIs over the last `days` days: owner only (403 for anyone else, which is "nothing to show", not a failure). */
  outcomes: (org: string, days: number) => Promise<Outcomes>
  /** How each aim's KPI stands around the day its epic shipped: owner only, as `outcomes`. */
  readings: (org: string) => Promise<Readings>
  /** A KPI's history, newest first, the entries a later one superseded included: owner only. */
  numberHistory: (org: string, kpi: string, limit: number) => Promise<NumberEntry[]>
  /** Enters a number of a KPI for a day (the node sets who and when); a second one for the same day wins and the first stays in the history. Owner only. */
  enterNumber: (org: string, input: NumberInput) => Promise<NumberEntry>
}

export const outcomesCalls = ({ get, post }: Transport): OutcomesCalls => ({
  outcomes: (org, days) => get<unknown>(at('GET /api/orgs/{org}/outcomes', { org }, { days })).then(checked(readOutcomes)),
  readings: (org) => get<unknown>(at('GET /api/orgs/{org}/outcomes/readings', { org })).then(checked(readReadings)),
  numberHistory: (org, kpi, limit) => get<unknown>(at('GET /api/orgs/{org}/outcomes/observations', { org }, { kpi, limit })).then(checked(readNumberHistory)),
  enterNumber: (org, input) => post<unknown>(at('POST /api/orgs/{org}/outcomes/observations', { org }), input).then(checked(readNumberEntry)),
})
