import type { PushSubscriptionList } from '../../../../bindings/PushSubscriptionList'
import type { PushTokenList } from '../../../../bindings/PushTokenList'
import { at } from '../routes'
import { checked, type Transport } from './transport'

export interface DestinationCalls {
  /** The browsers subscribed to the owner's notifications. */
  pushSubscriptions: () => Promise<PushSubscriptionList>
  /** The owner's APNs tokens, each with the `id` a removal names. */
  pushTokens: () => Promise<PushTokenList>
  removePushToken: (id: string) => Promise<void>
}

// The calls only the page that lists where notices go makes: they are fetched with it (`api.calls(destinationCalls)`), not with the script every page loads.
export const destinationCalls = ({ get, remove }: Transport): DestinationCalls => ({
  pushSubscriptions: async () => checked((await import('../pushAnswers')).readPushSubscriptions)(await get<unknown>(at('GET /api/push/subscriptions'))),
  pushTokens: async () => checked((await import('../pushAnswers')).readPushTokens)(await get<unknown>(at('GET /api/push/tokens'))),
  removePushToken: async (id) => void (await remove(at('DELETE /api/push/tokens/{token}', { token: id }))),
})
