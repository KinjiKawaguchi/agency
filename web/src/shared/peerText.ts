import { printableText } from './printable'

/** How many characters of a sentence another node wrote are drawn; the rest is an ellipsis. */
export const PEER_TEXT_MOST = 200

/** What is read of a longer text before it is cut: a text of this many characters or more is cut for sure, whatever it is made of. */
const READ_LEAST = 4_000

/** Made for the first text and kept: every page that can show such a text brings this file, few of them show one, and it takes a slow device some milliseconds to make. */
let made: Intl.Segmenter | undefined
const graphemes = (): Intl.Segmenter => (made ??= new Intl.Segmenter('en', { granularity: 'grapheme' }))

/**
 * A sentence another node wrote about a node or a team (why a copy could not be renewed, why a team could not report), as it is drawn until the node gives a code the web says in its own words:
 * plain text on one line (a hidden character is `?`, and no markup or link is made of it, since it is only ever a text node), at most `PEER_TEXT_MOST` characters (as a person counts them, so
 * a flag or an emoji of several code points is not cut in the middle) and then an ellipsis, so that a long or odd sentence of a peer cannot take the screen.
 */
export function peerText(given: string): string {
  const head = given.length > READ_LEAST ? given.slice(0, READ_LEAST) : given
  const oneLine = printableText(head).replace(/\s+/gu, ' ').trim()
  let kept = ''
  let count = 0
  for (const { segment } of graphemes().segment(oneLine)) {
    if (count === PEER_TEXT_MOST) return `${kept.trimEnd()}…`
    kept += segment
    count += 1
  }
  return head === given ? kept : `${kept.trimEnd()}…`
}
