import { useCallback, useEffect, useRef, useState } from 'react'
import { ApiError } from '../api/client'
import type { ApiClient } from '../api/client'
import { type BrowserSupport, type NodeTakes, type PushDelivery, browserLabel, deliveryOf, isMadeWith, isWebPushOffered, keyBytes, pushCompany, subscriptionInput } from './webPush'

/** What failed: reading where it stands, turning it on, or turning it off (the notices then go on). */
export type WebPushStep = 'read' | 'on' | 'off'

/**
 * Where Web Push stands in this browser, for the notices page of the settings. `unsupported` (this browser has none, or it is an
 * iPhone, which has the app), `unavailable` (the node has no `webPush`), `denied` (the viewer refused notifications for
 * this page), `off`, `stale` (subscribed with a key the node no longer has: subscribe again), `on` (with what the node knows of how its push
 * service took the notices sent so far, and the company of that service when it is a known one).
 */
export type WebPushState = { kind: 'loading' } | { kind: 'unsupported' } | { kind: 'unavailable' } | { kind: 'denied' } | { kind: 'off' } | { kind: 'stale' } | { kind: 'on'; id: string; delivery: PushDelivery; company?: string } | { kind: 'failed'; during: WebPushStep; error: Error }

/** What the hook needs of the browser, so that a test stands in for it. */
export interface WebPushBrowser {
  support: () => BrowserSupport
  permission: () => NotificationPermission
  requestPermission: () => Promise<NotificationPermission>
  /** The worker's registration; waits until the worker is ready. */
  registration: () => Promise<{ pushManager: PushManager }>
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

type Api = Pick<ApiClient, 'about' | 'vapidKey' | 'registerPushSubscription' | 'removePushSubscription'>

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
async function whatTheNodeTakes(api: Api, device: string | undefined): Promise<NodeTakes> {
  const about = await api.about().catch(() => undefined)
  return {
    device: device !== undefined && about?.capabilities.includes(PUSH_DEVICE) === true ? device : undefined,
    hearsReplies: about?.capabilities.includes(AGENT_MESSAGES) === true,
    hearsTeamNodes: about?.capabilities.includes(TEAM_NODE_NOTICES) === true,
    hearsUnits: about?.capabilities.includes(UNIT_NOTICES) === true,
    hearsRules: about?.capabilities.includes(RULE_ACTIONS) === true,
  }
}

const failed = (during: WebPushStep, error: unknown): WebPushState => ({ kind: 'failed', during, error: error instanceof Error ? error : new Error(String(error)) })

/** Registers what the browser holds at the node (idempotent), and says whether it can be sent to. */
async function stateWithSubscription(api: Api, browser: WebPushBrowser, subscription: PushSubscription, key: Uint8Array, device: string | undefined): Promise<WebPushState> {
  if (!isMadeWith(subscription.options.applicationServerKey, key)) return { kind: 'stale' }
  const takes = await whatTheNodeTakes(api, device)
  const input = subscriptionInput(subscription.toJSON(), browserLabel(browser.support().userAgent), takes)
  if (input === undefined) return { kind: 'stale' }
  const registered = await api.registerPushSubscription(input)
  // `id` is the node's name for this browser's registration: the list of where notices are sent says which row is this browser's by it.
  const company = pushCompany(input.endpoint)
  return { kind: 'on', id: registered.id, delivery: deliveryOf(registered), ...(company === undefined ? {} : { company }) }
}

async function read(api: Api, browser: WebPushBrowser, device: string | undefined): Promise<WebPushState> {
  if (!isWebPushOffered(browser.support())) return { kind: 'unsupported' }
  let key: Uint8Array | undefined
  try {
    key = keyBytes((await api.vapidKey()).publicKey)
  } catch (error) {
    return error instanceof ApiError && error.status === 404 ? { kind: 'unavailable' } : failed('read', error)
  }
  if (key === undefined) return failed('read', new Error('The node sent a key that is not one.'))
  if (browser.permission() === 'denied') return { kind: 'denied' }
  const subscription = await (await browser.registration()).pushManager.getSubscription()
  if (subscription === null || browser.permission() !== 'granted') return { kind: 'off' }
  return stateWithSubscription(api, browser, subscription, key, device)
}

async function subscribe(api: Api, browser: WebPushBrowser, device: string | undefined): Promise<WebPushState> {
  // The permission is asked first and at once, inside the click: Firefox and Safari take a request that comes after an
  // await (the node's key is read) as not made by the person, and refuse it.
  const permission = browser.permission() === 'granted' ? 'granted' : await browser.requestPermission()
  if (permission !== 'granted') return permission === 'denied' ? { kind: 'denied' } : { kind: 'off' }
  const key = keyBytes((await api.vapidKey()).publicKey)
  if (key === undefined) return failed('on', new Error('The node sent a key that is not one.'))
  const { pushManager } = await browser.registration()
  const earlier = await pushManager.getSubscription()
  if (earlier !== null && !isMadeWith(earlier.options.applicationServerKey, key)) await earlier.unsubscribe()
  const subscription = await pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: key })
  return stateWithSubscription(api, browser, subscription, key, device)
}

/** Takes this browser's subscription off the node and then off the browser. The node's id is what registering the same endpoint answers. */
async function unsubscribe(api: Api, browser: WebPushBrowser): Promise<WebPushState> {
  const subscription = await (await browser.registration()).pushManager.getSubscription()
  if (subscription === null) return { kind: 'off' }
  const input = subscriptionInput(subscription.toJSON(), browserLabel(browser.support().userAgent))
  if (input !== undefined) await api.removePushSubscription((await api.registerPushSubscription(input)).id)
  await subscription.unsubscribe()
  return { kind: 'off' }
}

/**
 * Registers at the node the subscription this browser holds, when it holds one made with the node's key and still
 * has the permission. It asks for nothing, and reads nothing from the node unless there is something to register.
 * The page does it wherever the viewer is (not only on the Devices screen), so that a subscription the browser
 * renewed while the app was closed is registered the next time any page of the app is opened.
 */
export async function registerHeldSubscription(api: Api, browser: WebPushBrowser, device?: string): Promise<void> {
  if (!isWebPushOffered(browser.support()) || browser.permission() !== 'granted') return
  const subscription = await (await browser.registration()).pushManager.getSubscription()
  if (subscription === null) return
  const key = await api.vapidKey().then(
    (found) => keyBytes(found.publicKey),
    () => undefined,
  )
  if (key !== undefined) await stateWithSubscription(api, browser, subscription, key, device)
}

export interface WebPushControl {
  state: WebPushState
  /** What it is being turned to; `state` still says how it stood before. */
  changingTo: 'on' | 'off' | undefined
  turnOn: () => void
  turnOff: () => void
  readAgain: () => void
}

export function useWebPush(api: Api, browser: WebPushBrowser = realBrowser, device?: string): WebPushControl {
  const [state, setState] = useState<WebPushState>({ kind: 'loading' })
  const [changingTo, setChangingTo] = useState<'on' | 'off' | undefined>()
  // The device a registration names is read when the registration is made. Its arrival does not read the node again here: the page's own
  // registration (`WebPushRegistration`) tells the node when this browser is added.
  const deviceNow = useRef(device)
  deviceNow.current = device
  const readNow = useCallback(() => {
    read(api, browser, deviceNow.current).then(setState, (error: unknown) => setState(failed('read', error)))
  }, [api, browser])
  const change = (step: 'on' | 'off', work: () => Promise<WebPushState>): void => {
    setChangingTo(step)
    work()
      .catch((error: unknown) => failed(step, error))
      .then((next) => {
        setState(next)
        setChangingTo(undefined)
      })
  }
  useEffect(() => {
    readNow()
    return browser.support().hasServiceWorker ? browser.onSubscriptionChanged(readNow) : undefined
  }, [browser, readNow])
  return {
    state,
    changingTo,
    turnOn: () => change('on', () => subscribe(api, browser, deviceNow.current)),
    turnOff: () => change('off', () => unsubscribe(api, browser)),
    readAgain: () => {
      setState({ kind: 'loading' })
      readNow()
    },
  }
}
