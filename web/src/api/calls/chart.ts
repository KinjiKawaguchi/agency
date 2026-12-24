import type { OrgChart } from '../../../../bindings/OrgChart'
import { at } from '../routes'
import { checked, type Transport } from './transport'

export type { ChartHolds } from '../../../../bindings/ChartHolds'
export type { ChartMember } from '../../../../bindings/ChartMember'
export type { ChartMemberKind } from '../../../../bindings/ChartMemberKind'
export type { ChartSeat } from '../../../../bindings/ChartSeat'
export type { ChartRuntimeLead } from '../../../../bindings/ChartRuntimeLead'
export type { ChartTeam } from '../../../../bindings/ChartTeam'
export type { ChartUnit } from '../../../../bindings/ChartUnit'
export type { OrgChart } from '../../../../bindings/OrgChart'

export interface ChartCalls {
  /** Who is on the org's chart and who reports to whom, as the node works it out: its units (areas that nest, with what they hold and what waits in them) and its people and agents. 403 or 404 where the node does not give it to this viewer. */
  orgChart: (org: string) => Promise<OrgChart>
}

// The readers of a screen that loads on demand are fetched with it, not with the script every page loads: nothing reads an answer before the screen is asked for.
export const chartCalls = ({ get }: Transport): ChartCalls => ({
  orgChart: async (org) => {
    const raw = await get<unknown>(at('GET /api/orgs/{org}/chart', { org }))
    return checked((await import('../orgChartAnswers')).readOrgChart)(raw)
  },
})
