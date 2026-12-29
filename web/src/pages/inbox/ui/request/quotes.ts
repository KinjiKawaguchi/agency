// A comment on words chosen in a request's text begins with a line of those words in quotes, as the owner's box shows it before it is sent. Read back, the line leads to the words, where the
// request still has them. A comment on a place of a page has the place's own line instead (places/placedComment.ts).

const QUOTE = /^(?:“([^\n]+)”|「([^\n]+)」)(?:\n|$)/

/** Words on one line, as a quote has them. */
export const onOneLine = (words: string): string => words.replace(/\s+/g, ' ').trim()

/** A draft that begins with the quoted words; what was written stays under them. */
export const withQuote = (quoted: string, text: string): string => `${quoted}\n${text}`

/** The words a comment begins with in quotes, and the rest of it; none when it begins with no such line. */
export function quoteOf(text: string): { words: string; rest: string } | undefined {
  const found = QUOTE.exec(text)
  const words = found?.[1] ?? found?.[2]
  return found === null || words === undefined ? undefined : { words, rest: text.slice(found[0].length) }
}

/** Text with no spaces: words chosen over two paragraphs have a space between them that the document does not. */
const squashed = (text: string | null): string => (text === null ? '' : text.replace(/\s+/g, ''))

/** The smallest part of a body that holds the words; none when the body does not have them. */
export function partWith(body: Element | null, words: string): Element | undefined {
  const sought = squashed(words)
  if (body === null || sought === '' || !squashed(body.textContent).includes(sought)) return undefined
  const inner = [...body.children].find((child) => squashed(child.textContent).includes(sought))
  return inner === undefined ? body : partWith(inner, words)
}

/** Brings the words into view, and colours their part for a moment. A closed document that holds them is opened. */
export function showWords(body: Element | null, words: string): void {
  const part = partWith(body, words)
  if (part === undefined) return
  const closed = part.closest('details')
  if (closed !== null) closed.open = true
  const isStill = window.matchMedia?.('(prefers-reduced-motion: reduce)').matches === true
  // jsdom has neither scrolling nor animations.
  part.scrollIntoView?.({ behavior: isStill ? 'auto' : 'smooth', block: 'center' })
  part.animate?.([{ backgroundColor: 'var(--accent-soft)' }, { backgroundColor: isStill ? 'var(--accent-soft)' : 'transparent' }], { duration: 1600 })
}
