import type { ApiClient } from '../../../api/client'
import { at } from '../../../api/routes'
import { checked } from '../../../api/calls/transport'
import { readBudgetFunding, type BudgetFunding } from './fundingAnswers'

/** The permitted funding overview and home thresholds share the progress answer and the client's authenticated transport. */
export async function fundingFor(api: ApiClient, org: string): Promise<BudgetFunding> {
  return api.calls(({ get }) => get<unknown>(at('GET /api/orgs/{org}/progress', { org }, { days: 7 }))).then(checked(readBudgetFunding))
}
