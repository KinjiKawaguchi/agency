// The calls of the web client to its home node, one module for each feature: its routes, its readers and what it says of them. This list is the only place a feature is named for the
// client; adding one is a module and a line here. What every call shares (the sign-in, the token, the timing) is the transport, in `../client.ts`.
import { activityCalls } from './activity'
import { budgetCalls } from './budget'
import { chartCalls } from './chart'
import { claimCalls } from './claim'
import { conversationsCalls } from './conversations'
import { devicesCalls } from './devices'
import { evaluationCalls } from './evaluation'
import { historyCalls } from './history'
import { membersCalls } from './members'
import { metricsCalls } from './metrics'
import { outcomesCalls } from './outcomes'
import { pluginsCalls } from './plugins'
import { pushCalls } from './push'
import { telemetryCalls } from './telemetry'
import { ticketsCalls } from './tickets'
import type { Transport } from './transport'
import { usageCalls } from './usage'

export type * from './budget'
export type * from './chart'
export type * from './conversations'
export type * from './devices'
export type * from './history'
export type * from './members'
export type * from './plugins'
export type * from './push'
export type * from './telemetry'
export type * from './usage'

/** The feature modules, in the order their calls are put together. */
export const CALL_MODULES = [activityCalls, budgetCalls, chartCalls, claimCalls, conversationsCalls, devicesCalls, evaluationCalls, historyCalls, membersCalls, metricsCalls, outcomesCalls, pluginsCalls, pushCalls, telemetryCalls, ticketsCalls, usageCalls] as const

type UnionToIntersection<U> = (U extends unknown ? (value: U) => void : never) extends (value: infer I) => void ? I : never

/** The calls of every feature of the list, as one object type (each module declares its own). */
export type FeatureCalls = UnionToIntersection<ReturnType<(typeof CALL_MODULES)[number]>>

/** The calls of every feature, made with a transport. */
export const featureCalls = (transport: Transport): FeatureCalls => Object.assign({}, ...CALL_MODULES.map((feature) => feature(transport))) as FeatureCalls
