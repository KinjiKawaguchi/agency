import type { PushSubscription } from '../../../../bindings/PushSubscription'
import type { PushSubscriptionInput } from '../../../../bindings/PushSubscriptionInput'
import type { PushSubscriptionList } from '../../../../bindings/PushSubscriptionList'
import type { PushTokenInput } from '../../../../bindings/PushTokenInput'
import type { PushTokenList } from '../../../../bindings/PushTokenList'
import type { VapidKey } from '../../../../bindings/VapidKey'
import { at } from '../routes'
import { checked, type Transport } from './transport'

export type { PushEnvironment } from '../../../../bindings/PushEnvironment'
export type { PushToken } from '../../../../bindings/PushToken'
export type { PushTokenList } from '../../../../bindings/PushTokenList'
export type { PushTokenInput } from '../../../../bindings/PushTokenInput'
export type { PushFailure } from '../../../../bindings/PushFailure'
export type { PushSubscription } from '../../../../bindings/PushSubscription'
export type { PushEvent } from '../../../../bindings/PushEvent'
export type { PushSubscriptionInput } from '../../../../bindings/PushSubscriptionInput'
export type { PushSubscriptionList } from '../../../../bindings/PushSubscriptionList'
export type { VapidKey } from '../../../../bindings/VapidKey'

export interface PushCalls {
  /** Registers this phone's push token with the node. Idempotent: the node keeps one entry per token. */
  registerPushToken: (input: PushTokenInput) => Promise<void>
  /** The node's Web Push key, which a browser subscribes with. 404 (an `ApiError`) when the node has no Web Push. */
  vapidKey: () => Promise<VapidKey>
  /** The browsers subscribed to the owner's notifications. */
  pushSubscriptions: () => Promise<PushSubscriptionList>
  /** Registers this browser's subscription. Idempotent: the node keeps one entry per endpoint, and answers it with its `id`. */
  registerPushSubscription: (input: PushSubscriptionInput) => Promise<PushSubscription>
  /** Removes a subscription by its `id`. Removing one that is gone is not an error. */
  removePushSubscription: (id: string) => Promise<void>
  /** The owner's APNs tokens, each with the `id` a removal names. */
  pushTokens: () => Promise<PushTokenList>
  removePushToken: (id: string) => Promise<void>
}

// The readers of a screen that loads on demand are fetched with it, not with the script every page loads: nothing reads an answer before the screen is asked for.
const readers = () => import('../pushAnswers')

export const pushCalls = ({ get, post, remove }: Transport): PushCalls => ({
  registerPushToken: async (input) => void (await post<unknown>(at('POST /api/push/tokens'), input)),
  vapidKey: async () => checked((await readers()).readVapidKey)(await get<unknown>(at('GET /api/push/vapid'))),
  pushSubscriptions: async () => checked((await readers()).readPushSubscriptions)(await get<unknown>(at('GET /api/push/subscriptions'))),
  registerPushSubscription: (input) => post<PushSubscription>(at('POST /api/push/subscriptions'), input),
  removePushSubscription: async (id) => void (await remove(at('DELETE /api/push/subscriptions/{id}', { id }))),
  pushTokens: async () => checked((await readers()).readPushTokens)(await get<unknown>(at('GET /api/push/tokens'))),
  removePushToken: async (id) => void (await remove(at('DELETE /api/push/tokens/{token}', { token: id }))),
})
