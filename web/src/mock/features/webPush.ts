import type { PushSubscription } from '../../api/clientApi'
import { createMockWebPush, type ListedKind } from '../webPush.ts'
import type { MockFeature } from './feature.ts'

/** The node's Web Push routes (the key, and a subscription for each browser), and what a test reads of what the node holds. */
export interface WebPushOptions {
  /** True for a node with Web Push: it gives its key and keeps a subscription for each browser. Otherwise those routes answer 404, as a node without `webPush`. */
  webPush?: boolean
  /** With `webPush`: every browser's push service has refused the last notice it was sent. */
  webPushFailing?: boolean
  /** True for a node that ties a push registration to the device it names (the capability `pushDevice`): it takes `device` on a registration and drops the registrations of a device that is removed. Otherwise a registration that names one is refused (400). */
  pushDevice?: boolean
  /** True for a node that tells a team's node gone for 24 hours, and back (the capability `teamNodeNotices`): it takes the kind `teamNode` in the `events` of a registration. Otherwise it refuses the kind, as an older node does (400). */
  teamNodeNotices?: boolean
  /** True for a node that tells the owner of a version an agent's unit key signed (the capability `unitNotices`): it takes the kind `unit` in the `events` of a registration. Otherwise it refuses the kind, as an older node does (400). */
  unitNotices?: boolean
  /** True for a node that acts on a broken rule (the capability `ruleActions`): it takes the kind `rule` in the `events` of a registration. Otherwise it refuses the kind, as an older node does (400). */
  ruleActions?: boolean
}

/** The listed kinds a node with these options takes. */
const takenKinds = (options: WebPushOptions): ReadonlySet<ListedKind> =>
  new Set<ListedKind>([...(options.teamNodeNotices === true ? (['teamNode'] as const) : []), ...(options.unitNotices === true ? (['unit'] as const) : []), ...(options.ruleActions === true ? (['rule'] as const) : [])])

export interface WebPushApi {
  /** What the node holds of the browsers' registrations. */
  pushSubscriptions: () => readonly PushSubscription[]
  /** What the node comes to know of a browser's push service: the time it last took a notice, and the last time it did not. */
  recordPushDelivery: (id: string, delivery: Pick<PushSubscription, 'lastSucceededAt' | 'lastFailure'>) => void
}

export const webPushFeature: MockFeature<WebPushOptions, Pick<WebPushOptions, 'webPush' | 'webPushFailing'>, WebPushApi> = {
  capability: 'webPush',
  select: (options, context) => {
    const mock = createMockWebPush(() => context.now.toISOString(), options.webPushFailing === true, options.pushDevice === true ? context.deviceIds : undefined, takenKinds(options))
    // A node that ties registrations to devices drops the ones that name a device that is no longer the account's.
    if (options.pushDevice === true) context.onDeviceRemoved(() => mock.dropWithoutDevice(context.deviceIds()))
    return {
      answer: options.webPush === true ? (request, url, given) => mock.handle(request, url, () => given.readWrite(request)) : undefined,
      api: { pushSubscriptions: mock.subscriptions, recordPushDelivery: mock.recordDelivery },
    }
  },
  // A hosted member subscribes their own browser: these routes are not the owner's.
  isOwnerRoute: () => false,
  fromQuery: (_query, resolved) => ({ ...(resolved.webPush ? { webPush: true } : {}), ...(resolved.webPushFailing ? { webPushFailing: true } : {}) }),
  toQuery: ({ webPush, webPushFailing }) => [...(webPush === true ? [['webPush', '1'] as [string, string]] : []), ...(webPushFailing === true ? [['webPushFailing', '1'] as [string, string]] : [])],
}
