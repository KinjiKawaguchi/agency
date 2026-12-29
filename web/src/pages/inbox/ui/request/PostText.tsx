import '@/i18n/areas/openRequest'
import { useEffect, useState } from 'react'
import { useI18n } from '@/i18n'
import { printable } from '@/shared/printable'
import { PlainButton } from '@/shared/ui/plain-button'
import { partWith, quoteOf } from './quotes'

/** The text of a request that comments quote from: where it is, and what brings its words into view. */
export interface QuotedBody {
  id: string
  onShow: (words: string) => void
}

/** What a post says. One that begins with words of the request in quotes has them as the way to them; a line in quotes the request does not have is the text it is. */
export function PostText({ text, from }: { text: string; from: QuotedBody | undefined }) {
  const { t } = useI18n()
  const quote = from === undefined ? undefined : quoteOf(text)
  const words = quote?.words
  const bodyId = from?.id
  const [isInBody, setIsInBody] = useState(false)
  useEffect(() => {
    setIsInBody(bodyId !== undefined && words !== undefined && partWith(document.getElementById(bodyId), words) !== undefined)
  }, [bodyId, words])
  if (quote === undefined || from === undefined || !isInBody) return <span className="inbox-post-text">{text}</span>
  return (
    <>
      <PlainButton look="bare" className="inbox-post-place" title={t.openRequest.showWords} onClick={() => from.onShow(quote.words)}>
        {t.openRequest.quoted(printable(quote.words))}
      </PlainButton>
      {quote.rest === '' ? null : <span className="inbox-post-text">{quote.rest}</span>}
    </>
  )
}
