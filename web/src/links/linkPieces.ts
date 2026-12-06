import { authorityOf, openableUrl } from './linkTarget'

/** A piece of text as it was written, with the page it leads to when it is a link. */
export interface LinkPiece {
  text: string
  href: string | undefined
}

/** A web address as written: the scheme in any case, `://`, and the characters a URL may hold. */
const ADDRESS = /https?:\/\/[A-Za-z0-9\-._~:/?#[\]@!$&'()*+,;=%]*/gi

const count = (text: string, char: string): number => [...text].filter((each) => each === char).length

/** The punctuation that ends a sentence after an address, and a closing bracket that nothing in the address opened, are not part of it. */
function endsSentence(address: string): boolean {
  const last = address.slice(-1)
  if (".,;:!?'".includes(last)) return true
  if (last === ')') return count(address, ')') > count(address, '(')
  if (last === ']') return count(address, ']') > count(address, '[')
  return false
}

/** What may follow an address that ends in its host: Unicode White_Space, the end of the text, the punctuation that ends a sentence, or a closing bracket. */
const ENDS_A_HOST = /^(?:$|[\p{White_Space}.,;:!?'")\]}])/u

/**
 * The address written at the start of `found`, or `undefined` when it may not be opened. An address that ends in its host is a link only when what follows is
 * `ENDS_A_HOST`, a list of what may follow and not of what may not: anything else may be read as more of the host than the browser opens, so it is no link.
 */
function addressIn(found: string, after: string): { written: string; href: string } | undefined {
  const isHostOnly = found.length === found.indexOf('://') + 3 + authorityOf(found).length
  if (isHostOnly && !ENDS_A_HOST.test(after)) return undefined
  let written = found
  while (endsSentence(written)) written = written.slice(0, -1)
  const url = openableUrl(written)
  return url === undefined ? undefined : { written, href: url.href }
}

/** Cuts plain text into pieces: the web addresses in it that may be opened (`openableUrl`), and the words between them, each exactly as written. */
export function linkPieces(text: string): LinkPiece[] {
  const pieces: LinkPiece[] = []
  let cursor = 0
  for (const match of text.matchAll(ADDRESS)) {
    const start = match.index
    const address = addressIn(match[0], text.slice(start + match[0].length))
    if (address === undefined) continue
    if (cursor < start) pieces.push({ text: text.slice(cursor, start), href: undefined })
    pieces.push({ text: address.written, href: address.href })
    cursor = start + address.written.length
  }
  if (cursor < text.length) pieces.push({ text: text.slice(cursor), href: undefined })
  return pieces
}
