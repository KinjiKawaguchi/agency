import type { BudgetStatus } from '../clientApi'
import { readBudget } from '../budgetAnswers'
import { at } from '../routes'
import type { Transport } from './transport'

export interface BudgetCalls {
  /** The team's weekly budget as the node computes it (this week, from Monday in the node's time zone): the state, what was spent, the cap, and whether a usage could not be read. */
  budget: (org: string, team: string) => Promise<BudgetStatus>
}

export const budgetCalls = ({ get }: Transport): BudgetCalls => ({
  budget: (org, team) => get<unknown>(at('GET /api/orgs/{org}/teams/{team}/budget', { org, team })).then(readBudget),
})
