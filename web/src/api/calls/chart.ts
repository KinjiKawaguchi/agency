import type { OrgChart } from '../../../../bindings/OrgChart'
import { readOrgChart } from '../orgChartAnswers'
import { at } from '../routes'
import { checked, type Transport } from './transport'

export type { ChartHolds } from '../../../../bindings/ChartHolds'
export type { ChartMember } from '../../../../bindings/ChartMember'
export type { ChartMemberKind } from '../../../../bindings/ChartMemberKind'
export type { ChartRuntimeLead } from '../../../../bindings/ChartRuntimeLead'
export type { ChartTeam } from '../../../../bindings/ChartTeam'
export type { ChartUnit } from '../../../../bindings/ChartUnit'
export type { OrgChart } from '../../../../bindings/OrgChart'

export interface ChartCalls {
  /** Who is on the org's chart and who reports to whom, as the node works it out: its units (areas that nest, with what they hold and what waits in them) and its people and agents. 403 or 404 where the node does not give it to this viewer. */
  orgChart: (org: string) => Promise<OrgChart>
}

export const chartCalls = ({ get }: Transport): ChartCalls => ({
  orgChart: (org) => get<unknown>(at('GET /api/orgs/{org}/chart', { org })).then(checked(readOrgChart)),
})
