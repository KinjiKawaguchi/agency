// Which output of an attached plugin each KPI of an org takes its numbers from (`GET /api/orgs/<org>/kpi-sources`, the owner's alone; a node without the capability `kpiSources` is not asked).
import type { KpiSource } from '../../../../bindings/KpiSource'
import type { KpiSourceList } from '../../../../bindings/KpiSourceList'
import { at } from '../routes'
import { list, obj, reading, text } from '../shape'
import { checked, type Transport } from './transport'

export type { KpiSource } from '../../../../bindings/KpiSource'

const readSources = reading<KpiSourceList>(obj<KpiSourceList>({ sources: list(obj<KpiSource>({ kpi: text, unit: text, plugin: text, output: text })) }), 'kpiSources')

export const kpiSourcesCalls = ({ get }: Transport) => ({
  kpiSources: async (org: string): Promise<KpiSource[]> => checked(readSources)(await get<unknown>(at('GET /api/orgs/{org}/kpi-sources', { org }))).sources,
})
