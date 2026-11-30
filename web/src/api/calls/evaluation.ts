import { readEffort, readEvaluation } from '../evaluationAnswers'
import type { Effort, Evaluation } from '../evaluationApi'
import { at } from '../routes'
import { checked, type Transport } from './transport'

export interface EvaluationCalls {
  /** How fast each team of the org ships: merged pull requests, lead times, red main, reverts, cost. */
  evaluation: (org: string, days: number) => Promise<Evaluation>
  /** What each team of the org spent, by work type. */
  effort: (org: string, days: number) => Promise<Effort>
}

export const evaluationCalls = ({ get }: Transport): EvaluationCalls => ({
  evaluation: (org, days) => get<unknown>(at('GET /api/orgs/{org}/evaluation', { org }, { days })).then(checked(readEvaluation)),
  effort: (org, days) => get<unknown>(at('GET /api/orgs/{org}/effort', { org }, { days })).then(checked(readEffort)),
})
