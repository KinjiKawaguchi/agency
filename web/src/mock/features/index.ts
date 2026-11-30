// The features of the Client API that the mock node answers, one module each. This list is the only place a feature is named for the mock node: the options
// it takes, the capabilities it says, the routes it answers, the routes a hosted member is refused, and how a running node is asked for it are all asked of
// the modules. Adding a feature is a module and a line here.
import { activityFeature } from './activity.ts'
import { budgetFeature } from './budget.ts'
import { chartFeature } from './chart.ts'
import { conversationsFeature } from './conversations.ts'
import { evaluationFeature } from './evaluation.ts'
import type { FeatureContext, MockFeature, ResolvedSettings } from './feature.ts'
import { historyFeature } from './history.ts'
import { membersFeature } from './members.ts'
import { outcomesFeature } from './outcomes.ts'
import { ticketsFeature } from './tickets.ts'
import { usageFeature } from './usage.ts'

/** The features, each with what it says of itself. */
const FEATURES = [activityFeature, budgetFeature, chartFeature, conversationsFeature, evaluationFeature, historyFeature, membersFeature, outcomesFeature, ticketsFeature, usageFeature] as const

/** The options of every feature, as one object type (each module declares its own). */
type UnionToIntersection<U> = (U extends unknown ? (value: U) => void : never) extends (value: infer I) => void ? I : never
type OptionsOf<F> = F extends MockFeature<infer Options> ? Options : never

/** What each feature of the list takes of a node's options. */
export type FeatureOptions = UnionToIntersection<OptionsOf<(typeof FEATURES)[number]>>

/** What an end-to-end test may ask of the node for the features: each feature says how it is asked for, in its own terms. */
export type AskedOfFeatures = UnionToIntersection<(typeof FEATURES)[number] extends infer F ? (F extends { toQuery: (asked: infer Asked) => unknown } ? Asked : never) : never>

/** What the features of a list are for one node: the capabilities it lists, and the answer it gives to a request (nothing when no feature has the route). */
export interface NodeFeatures {
  capabilities: readonly string[]
  answer: (request: Request, url: URL) => Promise<Response | undefined>
}

/**
 * What a list of features says and does together: the one place that asks each of them. The mock node's list is `FEATURES`; a test may make one of its own to
 * show what one entry is enough for.
 */
export function createRegistry<Options extends object, Asked extends object>(features: ReadonlyArray<MockFeature<Options, Asked>>) {
  return {
    /** Starts the features for a node made with these options (each is asked once, so that one may keep what it needs between requests). */
    start(options: Options, context: FeatureContext): NodeFeatures {
      const started = features.map((feature) => ({ capability: typeof feature.capability === 'function' ? feature.capability(options) : feature.capability, answer: feature.select(options, context) }))
      return {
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

const registry = createRegistry<FeatureOptions, AskedOfFeatures>(FEATURES)

export const startFeatures = registry.start
export const optionsFromQuery = registry.optionsFromQuery
export const queryOfFeatures = registry.queryOf
export const isOwnerRoute = registry.isOwnerRoute
