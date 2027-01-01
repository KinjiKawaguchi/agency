// The calls of the web client to its home node, one module for each feature: its routes, its readers and what it says of them. What every call shares (the sign-in, the token, the timing)
// is the transport, in `../client.ts`. This list is the features the script every page loads makes calls of (the shell, the notices, the outbox), and each call in it is in that script. The
// calls of a page that loads on demand are not here: that page imports their module and makes them with `api.calls(module)`, so adding one grows the page and not the first script.
import { conversationsCalls } from './conversations'
import { devicesCalls } from './devices'
import { pushCalls } from './push'
import { telemetryCalls } from './telemetry'
import type { Transport } from './transport'

export type * from './budget'
export type * from './chart'
export type * from './convergence'
export type * from './conversations'
export type * from './deviceChanges'
export type * from './destinations'
export type * from './devices'
export type * from './history'
export type * from './members'
export type * from './plugins'
export type * from './push'
export type * from './telemetry'
export type * from './usage'

/** The feature modules, in the order their calls are put together. */
export const CALL_MODULES = [conversationsCalls, devicesCalls, pushCalls, telemetryCalls] as const

type UnionToIntersection<U> = (U extends unknown ? (value: U) => void : never) extends (value: infer I) => void ? I : never

/** The calls of every feature of the list, as one object type (each module declares its own). */
export type FeatureCalls = UnionToIntersection<ReturnType<(typeof CALL_MODULES)[number]>>

/** The calls of every feature, made with a transport. */
export const featureCalls = (transport: Transport): FeatureCalls => Object.assign({}, ...CALL_MODULES.map((feature) => feature(transport))) as FeatureCalls
