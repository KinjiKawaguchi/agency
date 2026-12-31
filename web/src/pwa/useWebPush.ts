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
export type WebPushState = { kind: 'loading' } | { kind: 'unsupported' } | { kind: 'unavailable' } | { kind: 'denied' } | { kind: 'off'; cleanupError?: Error } | RegistrationState | { kind: 'failed'; during: WebPushStep; error: Error; canTurnOff?: true }

const errorOf = (error: unknown): Error => error instanceof Error ? error : new Error(String(error))
const failed = (during: WebPushStep, error: unknown): WebPushState => ({ kind: 'failed', during, error: errorOf(error) })

async function currentSubscription(browser: WebPushBrowser): Promise<PushSubscription | null> {
  const registration = await browser.currentRegistration()
  return registration === undefined ? null : registration.pushManager.getSubscription()
}

async function read(api: PushApi, browser: WebPushBrowser, device: string | undefined): Promise<WebPushState> {
  if (!isWebPushOffered(browser.support())) return { kind: 'unsupported' }
  const subscription = await currentSubscription(browser)
  try {
    const key = keyBytes((await api.vapidKey()).publicKey)
    if (key === undefined) throw new Error('The node sent a key that is not one.')
    if (browser.permission() === 'denied') return { kind: 'denied' }
    if (subscription === null || browser.permission() !== 'granted') return { kind: 'off' }
    return await stateWithSubscription(api, browser, subscription, key, device)
  } catch (error) {
    if (subscription === null && error instanceof ApiError && error.status === 404) return { kind: 'unavailable' }
    return { kind: 'failed', during: 'read', error: errorOf(error), ...(subscription === null ? {} : { canTurnOff: true }) }
  }
}

const WORKER_WAIT_MS = 10_000

export class PushWorkerTimeoutError extends Error {}

/** A worker's readiness can stay pending when registration fails. A late worker can serve a new attempt. */
async function readyRegistration(browser: WebPushBrowser) {
  let timer: ReturnType<typeof setTimeout> | undefined
  const waiting = new Promise<never>((_, reject) => {
    timer = setTimeout(() => reject(new PushWorkerTimeoutError()), WORKER_WAIT_MS)
  })
  try {
    return await Promise.race([browser.registration(), waiting])
  } finally {
    clearTimeout(timer)
  }
}

async function subscribe(api: PushApi, browser: WebPushBrowser, device: string | undefined): Promise<WebPushState> {
  // The permission is asked first and at once, inside the click: Firefox and Safari take a request that comes after an
  // await (the node's key is read) as not made by the person, and refuse it.
  const permission = browser.permission() === 'granted' ? 'granted' : await browser.requestPermission()
  if (permission !== 'granted') return permission === 'denied' ? { kind: 'denied' } : { kind: 'off' }
  const key = keyBytes((await api.vapidKey()).publicKey)
  if (key === undefined) return failed('on', new Error('The node sent a key that is not one.'))
  const { pushManager } = await readyRegistration(browser)
  const earlier = await pushManager.getSubscription()
  if (earlier !== null && !isMadeWith(earlier.options.applicationServerKey, key)) await earlier.unsubscribe()
  const subscription = await pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: key })
  return stateWithSubscription(api, browser, subscription, key, device)
}

/** End delivery locally as soon as the viewer switches it off. Clearing the node's record uses the saved endpoint. */
async function unsubscribe(api: PushApi, browser: WebPushBrowser): Promise<WebPushState> {
  const subscription = await currentSubscription(browser)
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
  const request = useRef(0)
  const changing = useRef(false)
  const readNow = useCallback(() => {
    if (changing.current) return
    const id = ++request.current
    const show = (next: WebPushState) => { if (id === request.current) setState(next) }
    void read(api, browser, deviceNow.current).then(show, (error: unknown) => show(failed('read', error)))
  }, [api, browser])
  const change = (step: 'on' | 'off', work: () => Promise<WebPushState>): void => {
    if (changing.current) return
    changing.current = true
    request.current += 1
    setChangingTo(step)
    work()
      .catch((error: unknown) => failed(step, error))
      .then((next) => {
        changing.current = false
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
      if (changing.current) return
      setState({ kind: 'loading' })
      readNow()
    },
  }
}
