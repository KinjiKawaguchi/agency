import '@/i18n/areas/requestText'
import { useEffect, useRef, useState } from 'react'
import { useI18n } from '@/i18n'

// A request's mock (protocol.md, "Mocks"): the author's HTML, drawn where nothing of it can reach the app. It is not drawn in this page: the node serves a page of its own for it, with a policy of
// its own (the app's policy would be inherited by anything drawn from here, and would stop the mock's inline styles), and this puts that page in an iframe whose sandbox is `allow-scripts` and
// nothing else, so that the page has an opaque origin and no access to this one. The page cleans the mock and draws it in a nested frame with an empty sandbox (public/frame/mock.js).
// What passes between the two is one string each way: the page says it is ready (and is believed only from its own window), and this sends the mock once.

/** The page that draws a mock, and the word it says when it is ready to be sent one. */
export const RELAY_PATH = '/frame/mock.html'
export const READY_WORD = 'agency-mock-ready'

/** How long the page is waited for before the words stand in place of the mock (a node that does not serve it, a frame that is refused). */
export const READY_WAIT_MS = 5_000

/** A short fingerprint of the mock, so that a mock that is replaced is drawn by a new page: the page takes one mock, once. */
export function fingerprintOf(text: string): string {
  let hash = 2166136261
  for (let index = 0; index < text.length; index += 1) hash = Math.imul(hash ^ text.charCodeAt(index), 16777619) >>> 0
  return `${text.length}-${hash.toString(16)}`
}

interface MockFrameProps {
  /** The part's own title: what the mock is of, said in words where it cannot be drawn. */
  title: string | undefined
  /** Who made the mock: its heading says whose it is, and the frame is named by it. */
  author: string
  html: string
  fallback: string
}

type Drawing = 'waiting' | 'ready' | 'refused'

function Relay({ title, author, html, fallback }: MockFrameProps) {
  const { t } = useI18n()
  const text = t.requestText.explanation
  const frame = useRef<HTMLIFrameElement>(null)
  const [drawing, setDrawing] = useState<Drawing>('waiting')
  useEffect(() => {
    const window_ = frame.current?.contentWindow
    const onMessage = (event: MessageEvent) => {
      // Only the page of this frame, and only its one word: nothing else is read from it.
      if (window_ === null || window_ === undefined || event.source !== window_ || event.data !== READY_WORD) return
      window.removeEventListener('message', onMessage)
      window_.postMessage(JSON.stringify({ html, fallback }), '*')
      setDrawing('ready')
    }
    window.addEventListener('message', onMessage)
    const timer = window.setTimeout(() => setDrawing((now) => (now === 'waiting' ? 'refused' : now)), READY_WAIT_MS)
    return () => {
      window.removeEventListener('message', onMessage)
      window.clearTimeout(timer)
    }
  }, [html, fallback])
  if (drawing === 'refused') return <MockWords title={title} author={author} fallback={fallback} />
  return (
    <div className="inbox-exp-part is-wide inbox-exp-mock-part">
      <p className="inbox-exp-title">{text.mock(author)}</p>
      {drawing === 'waiting' ? <p className="muted" role="status">{text.mockDrawing}</p> : null}
      <iframe
        ref={frame}
        className={`inbox-exp-mock${drawing === 'ready' ? '' : ' is-waiting'}`}
        title={text.mock(author)}
        src={RELAY_PATH}
        sandbox="allow-scripts"
        referrerPolicy="no-referrer"
      />
    </div>
  )
}

/** What the mock says in words, for a mock that cannot be drawn. */
export function MockWords({ title, author, fallback }: { title: string | undefined; author: string; fallback: string }) {
  const { t } = useI18n()
  return (
    <div className="inbox-exp-part is-wide">
      <p className="inbox-exp-title">{t.requestText.explanation.mock(author)}</p>
      {title === undefined ? null : <p className="inbox-post-text"><b>{title}</b></p>}
      <p className="muted">{t.requestText.explanation.mockNotDrawn}</p>
      <p className="inbox-post-text">{fallback}</p>
    </div>
  )
}

export function MockFrame(props: MockFrameProps) {
  return <Relay key={fingerprintOf(props.html + props.fallback)} {...props} />
}
