import type { QueryClient } from '@tanstack/react-query'
import { createApiClient, type ApiClient } from '../api/client'
import { decisionsQuery, meQuery, teamQuery } from '../api/queries'
import { createQueryClient } from '../api/queryClient'
import { createTelemetry, type Telemetry } from '../telemetry/telemetry'

/** What the app is drawn with, made before it is drawn. */
export interface Start {
  telemetry: Telemetry
  client: ApiClient
  queryClient: QueryClient
}

/** The claim page is a person's first page, before there is anything of the app for them: it has none of the app's bar and notices. */
export const isClaimPath = (path: string): boolean => path === '/claim' || path.startsWith('/claim/')

/**
 * Asks for what every page of the app reads as it is drawn: the viewer, and once the node has said who that is, the log of their decisions and the teams it lists for them. The screens
 * read the same queries, so they join a read that is on its way and use an answer that is there. The log goes with the teams: it takes a request that is decided already off the pile.
 * A read that fails is told by the screens and not here.
 */
export async function readAhead(api: ApiClient, queries: QueryClient): Promise<void> {
  const me = await queries.fetchQuery(meQuery(api)).catch(() => undefined)
  if (me === undefined) return
  void queries.prefetchQuery(decisionsQuery(api))
  for (const org of me.orgs) for (const team of org.teams) void queries.prefetchQuery(teamQuery(api, org.id, team.id))
}

/** Makes what the app at `path` is drawn with, and has it read ahead; the claim page has no teams to show, so nothing is asked for it. */
export function startOfApp(path: string): Start {
  const telemetry = createTelemetry()
  const client = createApiClient(undefined, undefined, { onSample: telemetry.record })
  const queryClient = createQueryClient()
  if (!isClaimPath(path)) void readAhead(client, queryClient)
  return { telemetry, client, queryClient }
}
