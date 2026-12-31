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
  /** Ends when what every page reads is there, or could not be read. */
  read: Promise<void>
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
  await Promise.all([
    ...(me.guest === undefined ? [queries.prefetchQuery({ ...aboutQuery(api), queryFn: readAbout })] : []),
    queries.prefetchQuery(decisionsQuery(api)),
    ...me.orgs.flatMap((org) => org.teams.map((team) => queries.prefetchQuery(teamQuery(api, org.id, team.id)))),
  ])
}

/** How long the first drawing waits for what is read ahead, in milliseconds. */
export const FIRST_DRAWING_WAITS_MS = 100

/**
 * Ends when what is read ahead is there, and after `FIRST_DRAWING_WAITS_MS` in any case. A page that is drawn before its answers is drawn twice, first as the shape of what comes, and the
 * answers wait for that drawing to end. Where the node answers at once the one drawing with everything in it is there sooner; where it does not, the shape is drawn as before.
 */
export const readOrLate = (read: Promise<unknown>): Promise<void> => Promise.race([read.then(() => undefined), new Promise<void>((resolve) => setTimeout(resolve, FIRST_DRAWING_WAITS_MS))])

/** Makes what the app at `path` is drawn with, and has it read ahead; the claim page has no teams to show, so nothing is asked for it. */
export function startOfApp(path: string): Start {
  const telemetry = createTelemetry()
  const client = createApiClient(undefined, undefined, { onSample: telemetry.record })
  const queryClient = createQueryClient()
  const read = isClaimPath(path) ? Promise.resolve() : readAhead(client, queryClient)
  return { telemetry, client, queryClient, read }
}
