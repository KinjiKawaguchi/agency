import type { NumberEntry, NumberInput, Outcomes, Readings, UnitReadings } from '../outcomesApi'
import { at } from '../routes'
import { checked, type Transport } from './transport'

export interface OutcomesCalls {
  /** The numbers of the org's KPIs over the last `days` days: owner only (403 for anyone else, which is "nothing to show", not a failure). */
  outcomes: (org: string, days: number) => Promise<Outcomes>
  /** How each aim's KPI stands around the day its epic shipped: owner only, as `outcomes`. */
  readings: (org: string) => Promise<Readings>
  /** Where the targets of a unit and of the units below it stand by each unit's own numbers: owner only. A node without the capability `unitReadings` is not asked. */
  unitReadings: (org: string, unit: string) => Promise<UnitReadings>
  /** A KPI's history, newest first, the entries a later one superseded included: owner only. */
  numberHistory: (org: string, kpi: string, limit: number) => Promise<NumberEntry[]>
  /** Enters a number of a KPI for a day (the node sets who and when); a second one for the same day wins and the first stays in the history. Owner only. */
  enterNumber: (org: string, input: NumberInput) => Promise<NumberEntry>
}

const readers = () => import('../outcomesAnswers')

// The readers of a screen that loads on demand are fetched with it, not with the script every page loads: nothing reads an answer before the screen is asked for.
export const outcomesCalls = ({ get, post }: Transport): OutcomesCalls => ({
  outcomes: async (org, days) => {
    const raw = await get<unknown>(at('GET /api/orgs/{org}/outcomes', { org }, { days }))
    return checked((await readers()).readOutcomes)(raw)
  },
  readings: async (org) => {
    const raw = await get<unknown>(at('GET /api/orgs/{org}/outcomes/readings', { org }))
    return checked((await readers()).readReadings)(raw)
  },
  unitReadings: async (org, unit) => {
    const raw = await get<unknown>(at('GET /api/orgs/{org}/units/{unit}/readings', { org, unit }))
    return checked((await readers()).readUnitReadings)(raw)
  },
  numberHistory: async (org, kpi, limit) => {
    const raw = await get<unknown>(at('GET /api/orgs/{org}/outcomes/observations', { org }, { kpi, limit }))
    return checked((await readers()).readNumberHistory)(raw)
  },
  enterNumber: async (org, input) => {
    const raw = await post<unknown>(at('POST /api/orgs/{org}/outcomes/observations', { org }), input)
    return checked((await readers()).readNumberEntry)(raw)
  },
})
