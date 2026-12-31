import '@/i18n/areas/requestText'
import { lazy, Suspense, useState, type ComponentProps, type LazyExoticComponent } from 'react'
import { useI18n } from '@/i18n'
import { askAgain } from '@/shared/lib/loading'
import { printableText } from '@/shared/printable'
import { FramedNotice } from '@/shared/ui/framed-notice'
import { PlainButton } from '@/shared/ui/plain-button'
import type PageMain from './PageMain'

function loadPage(): LazyExoticComponent<typeof PageMain> {
  return lazy(() => askAgain(() => import('./PageMain')).catch(() => {
    // Let the next request load its page even if this one had to fall back to text.
    pageMain = loadPage()
    return { default: PageFilesMissing }
  }))
}

let pageMain = loadPage()

/** The fallback is the author's plain text, including when the page's own client files are unavailable. */
export function RequestedPage(props: ComponentProps<typeof PageMain>) {
  const [Page] = useState(() => pageMain)
  const { t } = useI18n()
  return (
    <Suspense fallback={<p className="muted page-drawing" role="status">{t.requestText.explanation.pageDrawing}</p>}>
      <Page {...props} />
    </Suspense>
  )
}

function PageFilesMissing({ request }: ComponentProps<typeof PageMain>) {
  const { t } = useI18n()
  const text = t.requestText.explanation
  const [readsText, setReadsText] = useState(false)

  if (readsText) {
    const fallback = request.explanation?.page?.fallback
    return <p className="inbox-post-text page-words" role="status">{typeof fallback === 'string' ? printableText(fallback).trim() : ''}</p>
  }

  const actions = <>
    <PlainButton look="outline" onClick={() => window.location.reload()}>{text.pageLoadAgain}</PlainButton>
    <PlainButton look="outline" onClick={() => setReadsText(true)}>{text.pageReadText}</PlainButton>
  </>
  return <FramedNotice title={text.pageUnavailable} reason={text.pageFilesMissing} actions={actions} />
}
