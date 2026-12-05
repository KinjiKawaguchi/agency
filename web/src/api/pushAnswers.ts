// What the node keeps of the notices it sends: the browsers and apps that are registered for them, and the key a browser registers with. Each is read once, here, before the settings
// screen of the notices draws it.
import type { PushEvent } from '../../../bindings/PushEvent'
import type { PushSubscriptionList, PushTokenList, VapidKey } from './clientApi'
import { list, maybe, obj, reading, text, word } from './shape'

const failure = obj({ at: text, reason: text })
const events = list(word<PushEvent>())

export const readPushSubscriptions = reading(
  obj<PushSubscriptionList>({
    subscriptions: list(obj({ id: text, endpoint: text, label: text, registeredAt: text, events, keyId: text, lastSucceededAt: maybe(text), lastFailure: maybe(failure), device: maybe(text) })),
  }),
  'push subscriptions',
)

export const readPushTokens = reading(
  obj<PushTokenList>({
    tokens: list(
      obj({
        id: text,
        token: text,
        environment: word(),
        label: text,
        registeredAt: text,
        events,
        lastSucceededAt: maybe(text),
        lastFailure: maybe(failure),
        device: maybe(text),
        guest: maybe(obj({ member: text, org: text })),
      }),
    ),
  }),
  'push tokens',
)

export const readVapidKey = reading(obj<VapidKey>({ publicKey: text, keyId: text }), 'push key')
