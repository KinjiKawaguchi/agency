import { useCallback, useEffect, useRef, useState, type RefObject } from 'react'
import { newsOf, type PageNews } from '../../model/places'
import { libraryRefsOf } from './libraryRefs'
import { loadLibraries, type FetchLibrary } from './loadLibraries'
import { DRAW_WAIT_MS, PROBE_WAIT_MS, READY_WAIT_MS, SILENCE_MS, WATCH_EVERY_MS } from './pageLimits'
import { FROM_RELAY, type ToRelay } from './relayWords'
import { isMeasuredEngine, isThreadApart } from './thread'

// The life of one page in its relay, from the app's side: wait for the relay, find out whether its thread is apart from this one, bring the page's libraries from the node, send the page once, wait for
// it to be drawn, and watch its heartbeat. Once it is drawn, it passes on what the relay tells of the page (its places, a place picked in it, the option it recommends) and takes the owner's commands to the
// relay (pick a place, stop picking, show a place). Everything that is read from the frame is read by the window it came from and by one of its words; nothing else of it is looked at.

/** `waiting` until the page is drawn, `running` while it is (with its scripts or not), `ended` when it was stopped (the reason is told), `refused` when the relay could not be had at all. */
export type PagePhase = { name: 'waiting' } | { name: 'running'; scripts: boolean } | { name: 'ended'; reason: 'slow' | 'hung' | 'moved' } | { name: 'refused' }

const WAITING: PagePhase = { name: 'waiting' }

/** What the app asks of the relay once the page is drawn with its scripts. */
export type PageCommand = Extract<ToRelay, { kind: 'pick' | 'pick-end' | 'show' }>

interface Options {
  /** How a library is had: from the home node, through the app's own calls. */
  fetchLibrary: FetchLibrary
  isEngineMeasured?: boolean
  /** Told what the relay says of the page once it is drawn; never before. */
  onNews?: ((news: PageNews) => void) | undefined
  /** Set to what sends a command to the relay while the page is drawn, and to none otherwise. */
  control?: { current: ((command: PageCommand) => void) | null } | undefined
}

/** Runs the page in `frame` (the relay's iframe) and tells where it is. A new `attempt` is a new relay: the relay takes one page once. */
export function usePageSession(frame: RefObject<HTMLIFrameElement | null>, html: string, fallback: string, attempt: number, { fetchLibrary, isEngineMeasured = isMeasuredEngine(navigator.userAgent), onNews, control }: Options): PagePhase {
  // The latest listener, read when news comes: a new one does not start the page again.
  const listener = useRef(onNews)
  useEffect(() => {
    listener.current = onNews
  }, [onNews])
  // The phase belongs to the attempt that reached it: a new attempt is waiting again, in the same render that asks for it, so that its frame is drawn and the effect below finds it.
  const [reached, setReached] = useState<{ attempt: number; phase: PagePhase }>({ attempt, phase: WAITING })
  const setPhase = useCallback((next: PagePhase): void => setReached({ attempt, phase: next }), [attempt])
  useEffect(() => {
    const relay = frame.current?.contentWindow
    if (relay === null || relay === undefined) return
    const abort = new AbortController()
    const waiting = new Map<string, () => void>()
    let lastBeat = performance.now()
    let isStopped = false
    // Whether the page that was sent was drawn: news of the page is taken only after that.
    let hasDrawn = false
    let runsScripts = false
    const stop = (next: PagePhase): void => {
      if (isStopped) return
      isStopped = true
      if (control !== undefined) control.current = null
      setPhase(next)
    }
    const onMessage = (event: MessageEvent): void => {
      if (event.source !== relay || typeof event.data !== 'string') return
      if (event.data === FROM_RELAY.beat) lastBeat = performance.now()
      else if (event.data === FROM_RELAY.moved) stop({ name: 'ended', reason: 'moved' })
      else if (!hasDrawn || isStopped) waiting.get(event.data)?.()
      else {
        const news = newsOf(event.data)
        if (news !== undefined && (news.kind !== 'selection' || runsScripts)) listener.current?.(news)
      }
    }
    const word = (name: string, ms: number): Promise<boolean> =>
      new Promise((resolve) => {
        const timer = window.setTimeout(() => resolve(false), ms)
        waiting.set(name, () => {
          window.clearTimeout(timer)
          resolve(true)
        })
      })
    const send = (message: ToRelay): void => relay.postMessage(JSON.stringify(message), '*')
    let watch: number | undefined
    // The heartbeat of a page that runs scripts: silence for SILENCE_MS ends it. A tab that is not shown has its timers slowed, the relay's heartbeat with them, so silence is counted only while it is shown.
    const startWatching = (): void => {
      lastBeat = performance.now()
      watch = window.setInterval(() => {
        if (document.hidden) lastBeat = performance.now()
        else if (performance.now() - lastBeat > SILENCE_MS) stop({ name: 'ended', reason: 'hung' })
      }, WATCH_EVERY_MS)
    }
    window.addEventListener('message', onMessage)
    void (async () => {
      const isReady = word(FROM_RELAY.ready, READY_WAIT_MS)
      if (!(await isReady)) return stop({ name: 'refused' })
      const scripts = isEngineMeasured && (await isThreadApart(async () => {
        const isDone = word(FROM_RELAY.probeDone, PROBE_WAIT_MS)
        send({ kind: 'probe' })
        if (!(await isDone)) throw new Error('the relay did not answer')
      }))
      const libraries = scripts ? await loadLibraries(libraryRefsOf(html), fetchLibrary, abort.signal) : []
      const isDrawn = word(FROM_RELAY.drawn, DRAW_WAIT_MS)
      send({ kind: 'page', html, fallback, scripts, libraries })
      if (!(await isDrawn)) return stop({ name: 'ended', reason: 'slow' })
      if (isStopped) return
      runsScripts = scripts
      hasDrawn = true
      if (scripts) startWatching()
      if (control !== undefined && scripts) control.current = send
      setPhase({ name: 'running', scripts })
    })()
    return () => {
      isStopped = true
      if (control !== undefined) control.current = null
      abort.abort()
      window.removeEventListener('message', onMessage)
      if (watch !== undefined) window.clearInterval(watch)
    }
  }, [frame, html, fallback, attempt, fetchLibrary, isEngineMeasured, setPhase, control])
  return reached.attempt === attempt ? reached.phase : WAITING
}
