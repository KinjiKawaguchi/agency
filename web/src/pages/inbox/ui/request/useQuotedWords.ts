import { useEffect, useState } from 'react'
import { partWith, quoteOf } from './quotes'

/** The text of a request that comments quote from: where it is, and what brings its words into view. */
export interface QuotedBody {
  id: string
  onShow: (words: string) => void
}

interface Quoted {
  words: string
  /** What the comment says after them. */
  rest: string
  /** Brings the words into view in the request. */
  show: () => void
}

/** The words of the request that a comment begins with in quotes, while the request has them. A line in quotes that it does not have is the text it is. */
export function useQuotedWords(text: string, from: QuotedBody | undefined): Quoted | undefined {
  const quote = from === undefined ? undefined : quoteOf(text)
  const words = quote?.words
  const bodyId = from?.id
  const [isInBody, setIsInBody] = useState(false)
  useEffect(() => {
    setIsInBody(bodyId !== undefined && words !== undefined && partWith(document.getElementById(bodyId), words) !== undefined)
  }, [bodyId, words])
  if (quote === undefined || from === undefined || !isInBody) return undefined
  return { ...quote, show: () => from.onShow(quote.words) }
}
