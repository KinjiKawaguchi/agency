import type { PushSubscription, PushSubscriptionInput, PushSubscriptionList, PushTokenInput, PushTokenList, VapidKey } from '../clientApi'
import { at } from '../routes'
import type { Transport } from './transport'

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

export const pushCalls = ({ get, post, remove }: Transport): PushCalls => ({
  registerPushToken: async (input) => void (await post<unknown>(at('POST /api/push/tokens'), input)),
  vapidKey: () => get<VapidKey>(at('GET /api/push/vapid')),
  pushSubscriptions: () => get<PushSubscriptionList>(at('GET /api/push/subscriptions')),
  registerPushSubscription: (input) => post<PushSubscription>(at('POST /api/push/subscriptions'), input),
  removePushSubscription: async (id) => void (await remove(at('DELETE /api/push/subscriptions/{id}', { id }))),
  pushTokens: () => get<PushTokenList>(at('GET /api/push/tokens')),
  removePushToken: async (id) => void (await remove(at('DELETE /api/push/tokens/{token}', { token: id }))),
})
