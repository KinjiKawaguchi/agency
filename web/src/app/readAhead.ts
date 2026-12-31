import type { QueryClient } from '@tanstack/react-query'
import type { About } from '../api/clientApi'
import { createApiClient, type ApiClient } from '../api/client'
import { aboutQuery, decisionsQuery, meQuery, teamQuery } from '../api/queries'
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

/** Asks the node now what it can do, and gives that answer to the first who reads it. The cache keeps the read, so one that comes later, or after a failure, asks anew. */
function askedAhead(api: ApiClient): () => Promise<About> {
  const early = api.about()
  // Its failure is heard here, as nobody waits for it when there is no viewer or a member the node hosts.
  early.catch(() => undefined)
  let isTaken = false
  return () => {
    if (isTaken) return api.about()
    isTaken = true
    return early.catch(() => api.about())
  }
}

/**
 * Asks for what every page of the app reads as it is drawn: the viewer, and once the node has said who that is, the log of their decisions and the teams it lists for them. The screens
 * read the same queries, so they join a read that is on its way and use an answer that is there. The log goes with the teams: it takes a request that is decided already off the pile.
 * A read that fails is told by the screens and not here.
 *
 * What the node can do is asked beside the viewer, since an owner's teams are read by it: asked after the viewer, it holds the teams back until the app has been drawn once more. The answer
 * is kept for an owner alone. A member the node hosts has theirs in the viewer, and no screen may find the node's own in the cache for them.
 */
export async function readAhead(api: ApiClient, queries: QueryClient): Promise<void> {
  const viewer = queries.fetchQuery(meQuery(api)).catch(() => undefined)
  const readAbout = askedAhead(api)
  const me = await viewer
  if (me === undefined) return
  if (me.guest === undefined) void queries.prefetchQuery({ ...aboutQuery(api), queryFn: readAbout })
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
