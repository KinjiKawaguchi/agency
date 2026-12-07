import type { TokenUsage } from '../../../../bindings/TokenUsage'
import { at } from '../routes'
import { checked, type Transport } from './transport'

export type { DayCost } from '../../../../bindings/DayCost'
export type { PersonUsage } from '../../../../bindings/PersonUsage'
export type { TokenCounts } from '../../../../bindings/TokenCounts'
export type { TokenUsage } from '../../../../bindings/TokenUsage'
export type { UsageWindow } from '../../../../bindings/UsageWindow'
export type { UsageWindowName } from '../../../../bindings/UsageWindowName'

export interface UsageCalls {
  usage: (org: string, team: string, days: number) => Promise<TokenUsage>
}

export const usageCalls = ({ get }: Transport): UsageCalls => ({
  usage: async (org, team, days) => checked((await import('../usageAnswers')).readTokenUsage)(await get<unknown>(at('GET /api/orgs/{org}/teams/{team}/usage', { org, team }, { days }))),
})
