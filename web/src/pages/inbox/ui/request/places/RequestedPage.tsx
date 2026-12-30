import '@/i18n/areas/requestText'
import { useEffect, useState, type ComponentProps } from 'react'
import { useI18n } from '@/i18n'
import { onDemand, useOnDemand } from '@/shared/lib/loading'
import { printableText } from '@/shared/printable'
import { FramedNotice } from '@/shared/ui/framed-notice'
import { PlainButton } from '@/shared/ui/plain-button'
import type PageMain from './PageMain'

const pageMain = onDemand(async () => (await import('./PageMain')).default)

/** The fallback is the author's plain text, including when the page's own client files are unavailable. */
export function RequestedPage(props: ComponentProps<typeof PageMain>) {
  const { t } = useI18n()
  const text = t.requestText.explanation
  const { part: Page, failures, ask } = useOnDemand(pageMain)
  const [readsText, setReadsText] = useState(false)
  useEffect(() => ask(), [ask])

  if (readsText) {
    const fallback = props.request.explanation?.page?.fallback
    return <p className="inbox-post-text page-words" role="status">{typeof fallback === 'string' ? printableText(fallback).trim() : ''}</p>
  }
  if (Page !== undefined) return <Page {...props} />
  if (failures === 0) return <p className="muted page-drawing" role="status">{text.pageDrawing}</p>

  const actions = <>
    <PlainButton look="outline" onClick={() => window.location.reload()}>{text.pageLoadAgain}</PlainButton>
    <PlainButton look="outline" onClick={() => setReadsText(true)}>{text.pageReadText}</PlainButton>
  </>
  return <FramedNotice title={text.pageUnavailable} reason={text.pageFilesMissing} actions={actions} />
}
