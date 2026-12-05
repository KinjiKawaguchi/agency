import { linkPieces } from './linkPieces'
import { authorityOf } from './linkTarget'

// The property of every link (docs/protocol.md, "Links"): a link never names a host other than the one it opens. Over texts made of the pieces an address is
// written with, and of those that can make one host read as another (a user name, an escape, a backslash, a bracket, a letter of another script that looks
// Latin, a number in a shorthand, a dot, a port), the host written in each link's text is the host the browser opens, and a link's text is its whole target.
// The texts come from a seeded generator, so a failure names a text that fails again.
const LABELS = ['example', 'evil', 'test', 'com', 'org', 'a', 'b', 'x-y', '0x7f', '127', '1', '8', '256', '010', 'а', 'е', '日本', 'é', '']
const TAILS = [
  '.', '-', '@', ':', '%2E', '%40', '\\', '/', '/a', '?q=1', '#f', '[', ']', '(', ')', 'а', 'ı', '٣', 'é', ' ', '. ', ', ', '_', '~', '!', '&',
  ':8080', 'evil.test', '@evil.test',
]

/**
 * Every character of the Basic Multilingual Plane in the classes that are drawn small, joined to what is next to them, or not drawn at all: format and control
 * characters, separators, dashes, other punctuation and marks. Taken from Unicode's classes, so that no one character is chosen by hand.
 */
const UNSEEN_OR_JOINING = Array.from({ length: 0x10000 }, (_, code) => String.fromCharCode(code)).filter(
  (char) => !/[\uD800-\uDFFF]/.test(char) && /[\p{Cf}\p{Cc}\p{Z}\p{Pd}\p{Po}\p{Mn}\p{Mc}]/u.test(char),
)

/** A small deterministic generator (mulberry32), so that the same texts are tried on every run. */
function random(seed: number): () => number {
  let state = seed
  return () => {
    state = (state + 0x6d2b79f5) | 0
    let mixed = Math.imul(state ^ (state >>> 15), 1 | state)
    mixed = (mixed + Math.imul(mixed ^ (mixed >>> 7), 61 | mixed)) ^ mixed
    return ((mixed ^ (mixed >>> 14)) >>> 0) / 4294967296
  }
}

/** A scheme, a host of one to four labels, a port or not, and a tail of the characters that could make it read as another host, the first of them half the time unseen or joining. */
function texts(count: number): string[] {
  const next = random(2307)
  const pick = (from: string[]): string => from[Math.floor(next() * from.length)] ?? ''
  const some = (from: string[], most: number): string[] => Array.from({ length: Math.floor(next() * (most + 1)) }, () => pick(from))
  return Array.from({ length: count }, () => {
    const host = [pick(LABELS), ...some(LABELS, 3)].join('.')
    const port = next() < 0.2 ? `:${Math.floor(next() * 70000)}` : ''
    const first = next() < 0.5 ? pick(UNSEEN_OR_JOINING) : ''
    return `${pick(['https://', 'http://', 'HTTPS://'])}${host}${port}${first}${some(TAILS, 3).join('')}`
  })
}

/**
 * The host and port a reader takes a link to name: what is written after `://` up to Unicode White_Space, the start of a path, a query or a fragment, or a sign
 * that ends a phrase, with a trailing dot or colon taken off, in small letters. A character that is none of these, after the host, is read as more of it, and a
 * character that is not drawn is read as nothing between the letters on each side.
 */
function readHost(text: string): string {
  const rest = text.slice(text.indexOf('://') + 3)
  const run = /^[^\p{White_Space}/?#,;!'")\]}]*/u.exec(rest)?.[0] ?? ''
  return run.replace(/[.:]+$/, '').toLowerCase()
}

describe('a link in authored text', () => {
  it('names the host it opens, and its text is its whole target, for every text the generator makes', () => {
    let links = 0
    for (const text of texts(20_000)) {
      let at = 0
      for (const piece of linkPieces(text)) {
        at += piece.text.length
        if (piece.href === undefined) continue
        links += 1
        const written = authorityOf(piece.text).replace(/\.$/, '').toLowerCase()
        expect(readHost(text.slice(at - piece.text.length)), text).toBe(written)
        expect(new URL(piece.href).hostname.replace(/\.$/, ''), text).toBe(written.replace(/:[0-9]+$/, '').replace(/\.$/, ''))
        expect(new URL(piece.href).href, text).toBe(new URL(piece.text).href)
      }
      expect(linkPieces(text).map((piece) => piece.text).join(''), text).toBe(text)
    }
    // The generator makes links too, or the property would hold of nothing.
    expect(links).toBeGreaterThan(500)
  })
})
