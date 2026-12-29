// The query of an org's KPI sources, with the call it makes: fetched with the page that draws it, not with the script every page loads.
import { queryOptions } from '@tanstack/react-query'
import { kpiSourcesCalls } from '../calls/kpiSources'
import type { ApiClient } from '../client'

export const kpiSourcesQuery = (api: ApiClient, org: string) => queryOptions({ queryKey: ['kpi-sources', org], queryFn: () => api.calls(kpiSourcesCalls).kpiSources(org) })
