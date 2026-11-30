import type { OrgChart } from '../clientApi'
import { readOrgChart } from '../orgChartAnswers'
import { at } from '../routes'
import { checked, type Transport } from './transport'

export interface ChartCalls {
  /** Who is on the org's chart and who reports to whom, as the node works it out: its units (areas that nest, with what they hold and what waits in them) and its people and agents. 403 or 404 where the node does not give it to this viewer. */
  orgChart: (org: string) => Promise<OrgChart>
}

export const chartCalls = ({ get }: Transport): ChartCalls => ({
  orgChart: (org) => get<unknown>(at('GET /api/orgs/{org}/chart', { org })).then(checked(readOrgChart)),
})
