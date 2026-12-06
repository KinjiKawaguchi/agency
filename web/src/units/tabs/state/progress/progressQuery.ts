import { queryOptions } from '@tanstack/react-query'
import type { ApiClient } from '../../../../api/client'
import { checked } from '../../../../api/calls/transport'
import { at } from '../../../../api/routes'
import { POLL_MS } from '../../../../api/queries'
import { readOrgProgress, type OrgProgressRead } from './progressAnswers'

/** The periods the status tab offers, in days. */
export const PROGRESS_DAYS = [7, 14, 30] as const
export type ProgressDays = (typeof PROGRESS_DAYS)[number]

/** How the org is doing over the last `days` days; the node answers the owner alone (403 or 404 to anyone else). */
export const progressQuery = (api: ApiClient, org: string, days: ProgressDays) => queryOptions({
  queryKey: ['org-progress', org, days],
  queryFn: (): Promise<OrgProgressRead> => api.calls(({ get }) => get<unknown>(at('GET /api/orgs/{org}/progress', { org }, { days }))).then(checked(readOrgProgress)),
  refetchInterval: POLL_MS,
  retry: false,
})
