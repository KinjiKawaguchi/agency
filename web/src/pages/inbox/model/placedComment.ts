import { printable } from '@/shared/printable'
import { PLACE_ID, type Place } from '@/shared/lib/placeId'

// A comment about a place of a request's page carries the place in its own words, so that the decision log, the team's runtime and every client read the same thing (docs/protocol.md, "Comments"):
// its first line is `[place #<id>: <heading>]`, and the comment follows on the next line. It is part of the text the owner's device signs; nothing else of the place travels.

const LINE = /^\[place #([^\s:\]]+): ([^\n]*)\]\n/

/** The line that names a place: its heading on one line, as it was shown. */
export const placeLine = (place: Place): string => `[place #${place.id}: ${printable(place.heading.replace(/\s+/g, ' ').trim())}]`

/** The text that is sent for `text` about `place`: the line, then the comment. With no place it is the comment alone. Both are trimmed as every sent text is. */
export const textWithPlace = (text: string, place: Place | undefined): string => (place === undefined ? text.trim() : `${placeLine(place)}\n${text.trim()}`)

/** What is sent and signed for a draft: no words are no words (a place alone says nothing), and words about a place carry its line. */
export const sentTextOf = (draft: { text: string; place?: Place | undefined }): string => (draft.text.trim() === '' ? '' : textWithPlace(draft.text, draft.place))

/** The quote inserted by the active section composer and what the viewer has written after it. */
export function embeddedQuoteOf(text: string, prefix: string | undefined): { prefix: string; note: string } | undefined {
  return prefix === undefined || !text.startsWith(prefix) ? undefined : { prefix, note: text.slice(prefix.length) }
}

/** A message of a thread read for its place: the place its first line names, and the rest; a text with no such line, or a line whose id is not of the place form, is the text as it is. */
export function placedOf(text: string): { place: Place | undefined; body: string } {
  const line = LINE.exec(text)
  const id = line?.[1]
  const heading = line?.[2]?.trim()
  if (line === null || id === undefined || heading === undefined || heading === '' || !PLACE_ID.test(id)) return { place: undefined, body: text }
  return { place: { id, heading }, body: text.slice(line[0].length) }
}
