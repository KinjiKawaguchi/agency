import type { TokenUsage } from '../clientApi'
import { at } from '../routes'
import type { Transport } from './transport'

export interface UsageCalls {
  usage: (org: string, team: string, days: number) => Promise<TokenUsage>
}

export const usageCalls = ({ get }: Transport): UsageCalls => ({
  usage: (org, team, days) => get<TokenUsage>(at('GET /api/orgs/{org}/teams/{team}/usage', { org, team }, { days })),
})
