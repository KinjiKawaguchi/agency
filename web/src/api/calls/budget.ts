import type { BudgetStatus } from '../../../../bindings/BudgetStatus'
import { at } from '../routes'
import { checked, type Transport } from './transport'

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

// The readers of a screen that loads on demand are fetched with it, not with the script every page loads: nothing reads an answer before the screen is asked for.
export const budgetCalls = ({ get }: Transport): BudgetCalls => ({
  budget: async (org, team) => {
    const raw = await get<unknown>(at('GET /api/orgs/{org}/teams/{team}/budget', { org, team }))
    return checked((await import('../budgetAnswers')).readBudget)(raw)
  },
})
