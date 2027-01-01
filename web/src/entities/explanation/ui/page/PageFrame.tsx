import '@/i18n/areas/requestText'
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { useApi } from '@/api/context'
import { pageLibraryCalls } from '@/api/calls/pageLibraries'
import { useI18n } from '@/i18n'
import { PlainButton } from '@/shared/ui/plain-button'
import type { PageBinding } from '../../model/binding'
import { fingerprintOf } from '../MockFrame'
import { RELOAD_EVERY_MS } from './pageLimits'
import { RELAY_PATH } from './relayWords'
import { usePageSession, type PagePhase } from './usePageSession'
import './page.css'

// A request's page (docs/protocol.md, "Request pages"): the author's HTML with its own scripts, drawn where nothing of it can reach the app. It is not drawn in this page: the node serves a page of its
// own for it, with a policy of its own (public/frame/page.js), and this puts that page in an iframe whose sandbox is `allow-scripts` and nothing else and which has no `allow`, so that it has an opaque
// origin, no storage or key of this app, and no camera, microphone, screen, clipboard or sound. What passes between the two is in `relayWords.ts`. The frame has the author's name and a border; it is
// never drawn in a notice, a widget or the step that signs.

interface PageFrameProps {
  /** Who made the page: its heading says whose it is, and the frame is named by it. */
  author: string
  /** The page; none when the node gave none that can be drawn (it was too long), and then its words stand in its place. */
  html: string | undefined
  fallback: string
  /** The open request's header, when it holds the thread and the decision beside this page: it is told the page's places and what the page recommends, and asks for a pick. */
  binding?: PageBinding | undefined
  /** Whether the page takes the main area of the open request (it fills it, under a band that says whose it is and that it is not the app's screen), rather than a place in its first post. */
  isMain?: boolean | undefined
  /** What the app draws over the page's frame, in the frame's own box (the comments' pins): the app's, never the page's. */
  overlay?: ReactNode | undefined
}

/** What heads the page: whose it is, and, in the main area, that it is not the app's screen. */
function PageBand({ author, isMain }: { author: string; isMain: boolean }) {
  const { t } = useI18n()
  const text = t.requestText.explanation
  if (!isMain) return <p className="inbox-exp-title">{text.page(author)}</p>
  return (
    <p className="inbox-exp-title page-band">
      <span>{text.page(author)}</span>
      <span>{text.pageNotApp}</span>
    </p>
  )
}

/** What the page says in words, in place of the page: where it cannot be drawn, and after it was ended. */
function PageWords({ author, fallback, note, isMain = false, children }: { author: string; fallback: string; note: string; isMain?: boolean | undefined; children?: ReactNode | undefined }) {
  return (
    <div className={`inbox-exp-part is-wide inbox-exp-page${isMain ? ' is-main' : ''}`}>
      <PageBand author={author} isMain={isMain} />
      <div className="page-words">
        <p className="muted">{note}</p>
        <p className="inbox-post-text">{fallback}</p>
        {children}
      </div>
    </div>
  )
}

/** Seconds left until the page may be loaded again, counted down while it waits. */
function useSecondsLeft(since: number, isCounting: boolean): number {
  const [now, setNow] = useState(() => Date.now())
  useEffect(() => {
    if (!isCounting) return
    setNow(Date.now())
    const timer = window.setInterval(() => setNow(Date.now()), 1_000)
    return () => window.clearInterval(timer)
  }, [isCounting])
  return Math.max(0, Math.ceil((since + RELOAD_EVERY_MS - now) / 1_000))
}

function Relay({ author, html, fallback, binding, isMain = false, overlay }: PageFrameProps & { html: string }) {
  const { t } = useI18n()
  const text = t.requestText.explanation
  const frame = useRef<HTMLIFrameElement>(null)
  const [attempt, setAttempt] = useState(0) // stand-in-ok(device): how many times this device has loaded the page again
  const [startedAt, setStartedAt] = useState(() => Date.now())
  const api = useApi()
  const fetchLibrary = useMemo(() => api.calls(pageLibraryCalls).pageLibrary, [api])
  const phase: PagePhase = usePageSession(frame, html, fallback, attempt, { fetchLibrary, onNews: binding?.onNews, control: binding?.control })
  const onPhase = binding?.onPhase
  useEffect(() => onPhase?.(phase), [onPhase, phase])
  const secondsLeft = useSecondsLeft(startedAt, phase.name === 'ended')
  if (phase.name === 'refused') return <PageWords author={author} fallback={fallback} note={text.pageNotDrawn} isMain={isMain} />
  if (phase.name === 'ended') {
    return (
      <PageWords author={author} fallback={fallback} note={{ hung: text.pageEnded, moved: text.pageMoved, slow: text.pageSlow }[phase.reason]} isMain={isMain}>
        <PlainButton
          look="outline"
          className="inbox-exp-page-again min-h-9 disabled:pointer-events-none disabled:opacity-50"
          disabled={secondsLeft > 0}
          onClick={() => {
            setStartedAt(Date.now())
            setAttempt((now) => now + 1)
          }}
        >
          {secondsLeft > 0 ? text.pageLoadAgainIn(secondsLeft) : text.pageLoadAgain}
        </PlainButton>
      </PageWords>
    )
  }
  return (
    <div className={`inbox-exp-part is-wide inbox-exp-page${isMain ? ' is-main' : ''}`}>
      <PageBand author={author} isMain={isMain} />
      {phase.name === 'waiting' ? <p className="muted page-words" role="status">{text.pageDrawing}</p> : null}
      <div className="page-frame-box">
        <iframe
          key={attempt}
          ref={frame}
          className={`inbox-exp-mock${isMain ? ' is-main' : ''}${phase.name === 'running' ? '' : ' is-waiting'}`}
          title={text.page(author)}
          src={RELAY_PATH}
          sandbox="allow-scripts"
          referrerPolicy="no-referrer"
        />
        {phase.name === 'running' ? overlay : null}
      </div>
    </div>
  )
}

/** A request's page, in its relay. A page that is replaced is drawn by a new relay: the relay takes one page once. */
export function PageFrame({ html, ...rest }: PageFrameProps) {
  const { t } = useI18n()
  const onPhase = rest.binding?.onPhase
  useLayoutEffect(() => {
    if (html === undefined) onPhase?.({ name: 'refused' })
  }, [html, onPhase])
  if (html === undefined) return <PageWords author={rest.author} fallback={rest.fallback} note={t.requestText.explanation.pageNotDrawn} isMain={rest.isMain} />
  return <Relay key={fingerprintOf(html + rest.fallback)} html={html} {...rest} />
}
