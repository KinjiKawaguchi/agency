import { failure, json, type MockFeature } from './feature.ts'

/** Which plugin output each KPI takes its numbers from (`GET /api/orgs/{org}/kpi-sources`, the owner's): one of the sample org's KPIs takes them from a plugin, the others are entered by hand. */
export interface KpiSourcesOptions {
  kpiSources?: boolean
}

const PATH = /^\/api\/orgs\/([^/]+)\/kpi-sources$/
const SOURCES = [{ kpi: 'lead-time', unit: 'app', plugin: 'uptime', output: 'answers' }]

export const kpiSourcesFeature: MockFeature<KpiSourcesOptions, KpiSourcesOptions> = {
  capability: 'kpiSources',
  select: (options) => (options.kpiSources !== true ? undefined : (request, url) => {
    const matched = PATH.exec(url.pathname)
    if (matched === null || request.method !== 'GET') return undefined
    return matched[1] === 'acme' ? json({ sources: SOURCES }) : failure(404, 'No such organization.')
  }),
  isOwnerRoute: (pathname) => PATH.test(pathname),
  fromQuery: (query) => (query?.get('kpiSources') === '1' ? { kpiSources: true } : {}),
  toQuery: ({ kpiSources }) => (kpiSources === true ? [['kpiSources', '1']] : []),
}
