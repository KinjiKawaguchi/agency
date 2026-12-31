import type { ApiClient } from '../api/client'
import { type BrowserSupport, type NodeTakes, type PushDelivery, browserLabel, deliveryOf, isMadeWith, isWebPushOffered, keyBytes, pushCompany, subscriptionInput } from './webPush'

/** What the hook needs of the browser, so that a test stands in for it. */
export interface WebPushBrowser {
  support: () => BrowserSupport
  permission: () => NotificationPermission
  requestPermission: () => Promise<NotificationPermission>
  /** The worker's registration; waits until the worker is ready. */
  registration: () => Promise<{ pushManager: PushManager }>
  /** The existing registration, when viewing or removing the browser's current subscription. */
  currentRegistration: () => Promise<{ pushManager: PushManager } | undefined>
  /** Calls `listener` when the worker says the browser renewed the subscription; returns the way to stop. */
  onSubscriptionChanged: (listener: () => void) => () => void
}

export const realBrowser: WebPushBrowser = {
  support: () => ({
    userAgent: navigator.userAgent,
    touchPoints: navigator.maxTouchPoints,
    isSecureContext: window.isSecureContext,
    hasServiceWorker: 'serviceWorker' in navigator,
    hasPushManager: 'PushManager' in window,
    hasNotification: 'Notification' in window,
  }),
  permission: () => Notification.permission,
  requestPermission: () => Notification.requestPermission(),
  registration: () => navigator.serviceWorker.ready,
  currentRegistration: () => navigator.serviceWorker.getRegistration('/'),
  onSubscriptionChanged: (listener) => {
    // A page that has a worker container which cannot be listened to (a stand-in, an old browser) has nothing to hear.
    if (typeof navigator.serviceWorker.addEventListener !== 'function') return () => undefined
    const onMessage = (event: MessageEvent): void => {
      if (typeof event.data === 'object' && event.data !== null && 'type' in event.data && event.data.type === 'push-subscription-changed') listener()
    }
    navigator.serviceWorker.addEventListener('message', onMessage)
    return () => navigator.serviceWorker.removeEventListener('message', onMessage)
  },
}

export type PushApi = Pick<ApiClient, 'about' | 'vapidKey' | 'registerPushSubscription' | 'removePushSubscription'>

/** The capability of a node that ties a registration to the device it names, and drops it when that device is removed. A node without it refuses a field it does not know. */
const PUSH_DEVICE = 'pushDevice'

/** The capability of a node that takes messages for agents and tells their replies. A node without it refuses the kind `reply`. */
const AGENT_MESSAGES = 'agentMessages'

/** The capability of a node that tells a team's node gone for 24 hours, and back. A node without it refuses the kind `teamNode`. */
const TEAM_NODE_NOTICES = 'teamNodeNotices'

/** The capability of a node that tells the owner of a version an agent's unit key signed. A node without it refuses the kind `unit`. */
const UNIT_NOTICES = 'unitNotices'

/** The capability of a node that tells the owner of a broken rule whose attachment names `notify`. A node without it refuses the kind `rule`. */
const RULE_ACTIONS = 'ruleActions'

/** What a registration may say that depends on the node: the device it names (`pushDevice`), whether it asks to hear replies (`agentMessages`), whether it asks to hear of a team's node (`teamNodeNotices`), whether it asks to hear of an agent's unit key (`unitNotices`), and whether it asks to hear of a broken rule (`ruleActions`). */
async function whatTheNodeTakes(api: PushApi, device: string | undefined): Promise<NodeTakes> {
  const about = await api.about().catch(() => undefined)
  return {
    device: device !== undefined && about?.capabilities.includes(PUSH_DEVICE) === true ? device : undefined,
    hearsReplies: about?.capabilities.includes(AGENT_MESSAGES) === true,
    hearsTeamNodes: about?.capabilities.includes(TEAM_NODE_NOTICES) === true,
    hearsUnits: about?.capabilities.includes(UNIT_NOTICES) === true,
    hearsRules: about?.capabilities.includes(RULE_ACTIONS) === true,
  }
}

export type RegistrationState = { kind: 'stale' } | { kind: 'on'; id: string; delivery: PushDelivery; company?: string }

/** Registers what the browser holds at the node (idempotent), and says whether it can be sent to. */
export async function stateWithSubscription(api: PushApi, browser: WebPushBrowser, subscription: PushSubscription, key: Uint8Array, device: string | undefined): Promise<RegistrationState> {
  if (!isMadeWith(subscription.options.applicationServerKey, key)) return { kind: 'stale' }
  const takes = await whatTheNodeTakes(api, device)
  const input = subscriptionInput(subscription.toJSON(), browserLabel(browser.support().userAgent), takes)
  if (input === undefined) return { kind: 'stale' }
  const registered = await api.registerPushSubscription(input)
  // `id` is the node's name for this browser's registration: the list of where notices are sent says which row is this browser's by it.
  const company = pushCompany(input.endpoint)
  return { kind: 'on', id: registered.id, delivery: deliveryOf(registered), ...(company === undefined ? {} : { company }) }
}

/**
 * Registers at the node the subscription this browser holds, when it holds one made with the node's key and still
 * has the permission. It asks for nothing, and reads nothing from the node unless there is something to register.
 * The page does it wherever the viewer is (not only on the Devices screen), so that a subscription the browser
 * renewed while the app was closed is registered the next time any page of the app is opened.
 */
export async function registerHeldSubscription(api: PushApi, browser: WebPushBrowser, device?: string): Promise<void> {
  if (!isWebPushOffered(browser.support()) || browser.permission() !== 'granted') return
  const subscription = await (await browser.registration()).pushManager.getSubscription()
  if (subscription === null) return
  const key = await api.vapidKey().then(
    (found) => keyBytes(found.publicKey),
    () => undefined,
  )
  if (key !== undefined) await stateWithSubscription(api, browser, subscription, key, device)
}
