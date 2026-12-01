import type { BudgetStatus } from '../../../../bindings/BudgetStatus'
import { readBudget } from '../budgetAnswers'
import { at } from '../routes'
import type { Transport } from './transport'

export type { BudgetPart } from '../../../../bindings/BudgetPart'
export type { BudgetState } from '../../../../bindings/BudgetState'
export type { BudgetStatus } from '../../../../bindings/BudgetStatus'
export type { OrgBudget } from '../../../../bindings/OrgBudget'
export type { Funding } from '../../../../bindings/Funding'
export type { FundingKind } from '../../../../bindings/FundingKind'
export type { Department } from '../../../../bindings/Department'

export interface BudgetCalls {
  /** The team's weekly budget as the node computes it (this week, from Monday in the node's time zone): the state, what was spent, the cap, and whether a usage could not be read. */
  budget: (org: string, team: string) => Promise<BudgetStatus>
}

export const budgetCalls = ({ get }: Transport): BudgetCalls => ({
  budget: (org, team) => get<unknown>(at('GET /api/orgs/{org}/teams/{team}/budget', { org, team })).then(readBudget),
})
