import type { Effort, Evaluation } from '../evaluationApi'
import { at } from '../routes'
import { checked, type Transport } from './transport'

export interface EvaluationCalls {
  /** How fast each team of the org ships: merged pull requests, lead times, red main, reverts, cost. */
  evaluation: (org: string, days: number) => Promise<Evaluation>
  /** What each team of the org spent, by work type. */
  effort: (org: string, days: number) => Promise<Effort>
}

// The readers of a screen that loads on demand are fetched with it, not with the script every page loads: nothing reads an answer before the screen is asked for.
export const evaluationCalls = ({ get }: Transport): EvaluationCalls => ({
  evaluation: async (org, days) => {
    const raw = await get<unknown>(at('GET /api/orgs/{org}/evaluation', { org }, { days }))
    return checked((await import('../evaluationAnswers')).readEvaluation)(raw)
  },
  effort: async (org, days) => {
    const raw = await get<unknown>(at('GET /api/orgs/{org}/effort', { org }, { days }))
    return checked((await import('../evaluationAnswers')).readEffort)(raw)
  },
})
