// The features of the Client API that the mock node answers, one module each. This list is the only place a feature is named for the mock node: the options
// it takes, the capabilities it says, the routes it answers, the routes a hosted member is refused, and how a running node is asked for it are all asked of
// the modules. Adding a feature is a module and a line here.
import { activityFeature } from './activity.ts'
import { budgetFeature } from './budget.ts'
import { chartFeature } from './chart.ts'
import { conversationsFeature } from './conversations.ts'
import { convergenceFeature } from './convergence.ts'
import { evaluationFeature } from './evaluation.ts'
import type { FeatureContext, MockFeature, ResolvedSettings } from './feature.ts'
import { historyFeature } from './history.ts'
import { kpiSourcesFeature } from './kpiSources.ts'
import { membersFeature } from './members.ts'
import { outcomesFeature } from './outcomes.ts'
import { pluginsFeature } from './plugins.ts'
import { projectProgressFeature } from './projectProgress.ts'
import { listedFeature } from './listed.ts'
import { progressFeature } from './progress.ts'
import { pushTokensFeature } from './pushTokens.ts'
import { requestHoldsFeature } from './requestHolds.ts'
import { telemetryFeature } from './telemetry.ts'
import { unitReadingsFeature } from './unitReadings.ts'
import { webPushFeature } from './webPush.ts'
import { ticketsFeature } from './tickets.ts'
import { timelinesFeature } from './timelines.ts'
import { usageFeature } from './usage.ts'

/** What a node that ties a push registration to a device, and one that tells a team's node gone, say of themselves: the capabilities, which no route of its own goes with. */
const pushDeviceFeature = listedFeature('pushDevice', 'pushDevice')
const teamNodeNoticesFeature = listedFeature('teamNodeNotices', 'teamNodeNotices')
const unitNoticesFeature = listedFeature('unitNotices', 'unitNotices')
/** A node that acts on a broken rule: it takes the push kind `rule`, and `notify` and `request` in an attachment's `onBroken`. */
const ruleActionsFeature = listedFeature('ruleActions', 'ruleActions')
/** A node that takes a device change that renames a device: the change is an op of the device changes route, which a node without the capability refuses. */
const deviceRenameFeature = listedFeature('deviceRename', 'deviceRename')
/** A node that gives each project's done tasks by window: it lists the capability, and its progress answer has `doneCounts` (read by the progress feature from the option of the same name). */
const projectDoneWindowsFeature = listedFeature('projectDoneWindows', 'projectDoneWindows')
/** A node that takes a priority decision, and one that serves a request's explanation: what each changes is read by the node where it happens. */
const prioritizeFeature = listedFeature('prioritize', 'prioritize')
const richRequestsFeature = listedFeature('richRequests', 'richRequests')
/** A node that takes a new ticket as a decision: the envelope kind `createTicket` answers no request, and the log keeps it. */
const createTicketFeature = listedFeature('createTicket', 'createTicket')
/** The capabilities of the talk list whose routes the conversations feature answers: the node says them when it was made with the options of the same name. */
const conversationSearchFeature = listedFeature('conversationSearch', 'conversationSearch')
const conversationUnreadFeature = listedFeature('conversationUnread', 'conversationUnread')

/** The node lists the requests in talk apart with the held ones: `requestHoldsFeature` answers the calls of both. */
const requestTalkFeature = listedFeature('requestTalk', 'requestHolds')

/** The features, each with what it says of itself. */
const FEATURES = [activityFeature, budgetFeature, chartFeature, convergenceFeature, conversationsFeature, conversationSearchFeature, conversationUnreadFeature, createTicketFeature, deviceRenameFeature, evaluationFeature, historyFeature, kpiSourcesFeature, membersFeature, outcomesFeature, pluginsFeature, prioritizeFeature, progressFeature, projectDoneWindowsFeature, projectProgressFeature, pushDeviceFeature, pushTokensFeature, requestHoldsFeature, requestTalkFeature, richRequestsFeature, teamNodeNoticesFeature, telemetryFeature, ticketsFeature, timelinesFeature, unitNoticesFeature, unitReadingsFeature, ruleActionsFeature, usageFeature, webPushFeature] as const

/** The options of every feature, as one object type (each module declares its own). */
type UnionToIntersection<U> = (U extends unknown ? (value: U) => void : never) extends (value: infer I) => void ? I : never
type OptionsOf<F> = F extends MockFeature<infer Options> ? Options : never
type ApiOf<F> = F extends MockFeature<object, object, infer Api> ? Api : never

/** What each feature of the list takes of a node's options. */
export type FeatureOptions = UnionToIntersection<OptionsOf<(typeof FEATURES)[number]>>

/** What an end-to-end test may ask of the node for the features: each feature says how it is asked for, in its own terms. */
export type AskedOfFeatures = UnionToIntersection<(typeof FEATURES)[number] extends infer F ? (F extends { toQuery: (asked: infer Asked) => unknown } ? Asked : never) : never>

/** What the features hand to a test, as one object (each module declares its own part). */
export type FeatureApi = UnionToIntersection<ApiOf<(typeof FEATURES)[number]>>

/** What the features of a list are for one node: the capabilities it lists, and the answer it gives to a request (nothing when no feature has the route). */
export interface NodeFeatures<Api extends object = object> {
  capabilities: readonly string[]
  answer: (request: Request, url: URL) => Promise<Response | undefined>
  /** What the features hand to a test, put together. */
  api: Api
}

/**
 * What a list of features says and does together: the one place that asks each of them. The mock node's list is `FEATURES`; a test may make one of its own to
 * show what one entry is enough for.
 */
export function createRegistry<Options extends object, Asked extends object, Api extends object = object>(features: ReadonlyArray<MockFeature<Options, Asked>>) {
  return {
    /** Starts the features for a node made with these options (each is asked once, so that one may keep what it needs between requests). */
    start(options: Options, context: FeatureContext): NodeFeatures<Api> {
      const started = features.map((feature) => {
        const selected = feature.select(options, context)
        const hasApi = typeof selected === 'object' && selected !== null
        return { capability: typeof feature.capability === 'function' ? feature.capability(options) : feature.capability, answer: hasApi ? selected.answer : selected, api: hasApi ? selected.api : {} }
      })
      return {
        api: Object.assign({}, ...started.map(({ api }) => api)) as Api,
        // A feature is a capability of the node when it has one to say and the node has the feature.
        capabilities: started.flatMap(({ capability, answer }) => (capability !== undefined && answer !== undefined ? [capability] : [])),
        // The answer of the first feature that has this request's route and is on, or nothing.
        answer: async (request, url) => {
          for (const { answer } of started) {
            if (answer === undefined) continue
            const answered = await answer(request, url, context)
            if (answered !== undefined) return answered
          }
          return undefined
        },
      }
    },
    /** The options the features take, read from the query of a reset of the running mock node. */
    optionsFromQuery: (query: URLSearchParams | undefined, resolved: ResolvedSettings): Options => Object.assign({}, ...features.map((feature) => feature.fromQuery(query, resolved))) as Options,
    /** The query of a reset of the running mock node that asks for the features, from what an end-to-end test asked: the other half of `optionsFromQuery`. */
    queryOf: (asked: Asked): Array<[string, string]> => features.flatMap((feature) => feature.toQuery(asked)),
    /** Whether a path is one of the owner's, which a hosted member is refused. */
    isOwnerRoute: (pathname: string): boolean => features.some((feature) => feature.isOwnerRoute(pathname)),
  }
}

const registry = createRegistry<FeatureOptions, AskedOfFeatures, FeatureApi>(FEATURES)

export const startFeatures = registry.start
export const optionsFromQuery = registry.optionsFromQuery
export const queryOfFeatures = registry.queryOf
export const isOwnerRoute = registry.isOwnerRoute
