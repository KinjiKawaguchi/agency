// What one feature of the Client API is to the mock node: the capability the node says it has, the options that switch it on, the routes it answers,
// and whether a hosted member is refused them. The mock node holds a list of these and asks each in turn, so that adding a feature is one new module
// and one line in `features/index.ts`, and no shared file has to say anything of it.
import type { TeamView } from '../../api/teamview.ts'

/** The settings of the running node that a feature may depend on, as the node has worked them out from the query and the environment. */
export interface ResolvedSettings {
  /** The mock evaluation numbers are on (`evaluation=1` or `AGENCY_MOCK_EVALUATION=1`). */
  evaluation: boolean
  /** The mock activity feed is on (`activity=1` or `AGENCY_MOCK_ACTIVITY=1`). */
  activity: boolean
  /** The mock token use is on (`usage=1` or `AGENCY_MOCK_USAGE=1`). */
  usage: boolean
  /** The evaluation carries each team's participants (`participants=1` or `AGENCY_MOCK_PARTICIPANTS=1`). */
  participants: boolean
  /** The owner's outcomes are served (`outcomes=1` or `AGENCY_MOCK_OUTCOMES=1`). */
  outcomes: boolean
  /** The node has Web Push (`webPush=1` or `AGENCY_MOCK_WEBPUSH=1`). */
  webPush: boolean
  /** Every browser's push service has refused the last notice (`webPushFailing=1` or `AGENCY_MOCK_WEBPUSH_FAILING=1`). */
  webPushFailing: boolean
}

/** What a feature needs from the node it is a feature of. */
export interface FeatureContext {
  /** The time the node says it is, which is pinned in tests. */
  now: Date
  /** The ids of the teams of an org of the node's account, or nothing for an org the account is not in. */
  teamsOf: (org: string) => readonly string[] | undefined
  /** The team views the node holds, as they are when this is called (a decision that was made changes them). */
  views: () => ReadonlyMap<string, TeamView>
  /** The view of a team as the node serves it, or the answer the node refuses it with: a team that is not there, or one whose node has not been reached yet. */
  teamView: (org: string, team: string) => TeamView | Response
  /** The body of the owner's write, or the answer that refuses it: the page's token and JSON. */
  readWrite: (request: Request) => Promise<Response | { body: unknown }>
  /** The ids of the devices the account has, as they are when this is called. */
  deviceIds: () => ReadonlySet<string>
  /** Calls `listener` after a device of the account was removed, so that what a feature keeps of that device can go with it. */
  onDeviceRemoved: (listener: () => void) => void
}

/** The answer of a feature that the node has: a request for one of its routes is answered, and a request for any other is left to the node (nothing). */
export type Answer = (request: Request, url: URL, context: FeatureContext) => Response | undefined | Promise<Response | undefined>

/**
 * What a feature that keeps something between requests gives back besides its answer: the part of that which the mock node hands to a test (what the node has kept of the reports
 * it took, say). The node's own object holds these beside its own, so that no shared file names them.
 */
export interface Started<Api extends object = object> {
  /** Nothing when the feature is off: what it hands to a test is still there, and the node is without its routes. */
  answer: Answer | undefined
  api: Api
}

export interface MockFeature<Options extends object = object, Asked extends object = object, Api extends object = object> {
  /**
   * The name the node lists in the `capabilities` of `GET /api/about` when it has the feature, as docs/compatibility.md names it. A feature that is not a
   * capability of the node (it serves the owner's numbers, or something the node does not serve yet) has none, and is never listed. A feature whose capability
   * depends on how it was made (a route of it that a node may or may not have) gives it by the options, and nothing when the node has not got it.
   */
  capability?: string | ((options: Options) => string | undefined)
  /**
   * What the node has of the feature, by the options it was made with: nothing when it has not, and when it has, the feature's answer, with its options
   * already taken in. This is the one place the options are looked at: the answer given back never looks at them again. It is called once for a node, so a
   * feature that keeps something between requests (the numbers the owner entered) keeps it in the answer it returns. A feature without a capability may
   * answer its routes while it is off, with what the node answers then (a refusal with its words). A feature that hands something to a test gives it with the answer
   * (`Started`).
   */
  select: (options: Options, context: FeatureContext) => Answer | Started<Api> | undefined
  /** Whether the path is one a hosted member is refused: the owner's. */
  isOwnerRoute: (pathname: string) => boolean
  /**
   * How a running mock node (`vite preview`) is asked for the feature: the options it takes, read from the query of `POST /__mock/reset`.
   * Nothing for a query that does not ask for it. `resolved` holds the settings the running node has already worked out (a setting may come from the query
   * or from the environment), so that a feature never reads the environment itself.
   */
  fromQuery: (query: URLSearchParams | undefined, resolved: ResolvedSettings) => Partial<Options>
  /** What an end-to-end test asks of the feature, as the query that `fromQuery` reads: the other half of it, kept in the same module so that the two agree. */
  toQuery: (asked: Asked) => Array<[string, string]>
}

export const json = (body: unknown, status = 200): Response => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })

export const failure = (status: number, message: string): Response => json({ error: message }, status)
