import { useCallback, useEffect, useRef, useState } from 'react'
import { ApiError } from '../api/client'
import { type PushApi, type RegistrationState, type WebPushBrowser, realBrowser, stateWithSubscription } from './pushRegistration'
import { browserLabel, isMadeWith, isWebPushOffered, keyBytes, subscriptionInput } from './webPush'

/** What failed: reading where it stands, turning it on, or turning it off (the notices then go on). */
export type WebPushStep = 'read' | 'on' | 'off'

/**
 * Where Web Push stands in this browser, for the notices page of the settings. `unsupported` (this browser has none, or it is an
 * iPhone, which has the app), `unavailable` (the node has no `webPush`), `denied` (the viewer refused notifications for
 * this page), `off`, `stale` (subscribed with a key the node no longer has: subscribe again), `on` (with what the node knows of how its push
 * service took the notices sent so far, and the company of that service when it is a known one).
 */
export type WebPushState = { kind: 'loading' } | { kind: 'unsupported' } | { kind: 'unavailable' } | { kind: 'denied' } | { kind: 'off'; cleanupError?: Error } | RegistrationState | { kind: 'failed'; during: WebPushStep; error: Error }

const errorOf = (error: unknown): Error => error instanceof Error ? error : new Error(String(error))
const failed = (during: WebPushStep, error: unknown): WebPushState => ({ kind: 'failed', during, error: errorOf(error) })

async function read(api: PushApi, browser: WebPushBrowser, device: string | undefined): Promise<WebPushState> {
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

async function subscribe(api: PushApi, browser: WebPushBrowser, device: string | undefined): Promise<WebPushState> {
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

/** End delivery locally as soon as the viewer switches it off. Clearing the node's record uses the saved endpoint. */
async function unsubscribe(api: PushApi, browser: WebPushBrowser): Promise<WebPushState> {
  const subscription = await (await browser.registration()).pushManager.getSubscription()
  if (subscription === null) return { kind: 'off' }
  const input = subscriptionInput(subscription.toJSON(), browserLabel(browser.support().userAgent))
  const node = input === undefined ? undefined : api.registerPushSubscription(input).then(({ id }) => api.removePushSubscription(id))
  const [removed, local] = await Promise.allSettled([node, subscription.unsubscribe()])
  if (local.status === 'rejected') throw local.reason
  return removed.status === 'fulfilled' ? { kind: 'off' } : { kind: 'off', cleanupError: errorOf(removed.reason) }
}

export interface WebPushControl {
  state: WebPushState
  /** What it is being turned to; `state` still says how it stood before. */
  changingTo: 'on' | 'off' | undefined
  turnOn: () => void
  turnOff: () => void
  readAgain: () => void
}

export function useWebPush(api: PushApi, browser: WebPushBrowser = realBrowser, device?: string): WebPushControl {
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
