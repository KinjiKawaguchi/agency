import { printable } from '../../../shared/printable'
import { FROM_RELAY, FROM_RELAY_ABOUT } from '../page/relayWords'

// The places of a request's page (docs/glossary.md, "Place"; docs/request-page-guide.md, "Named places") as the relay lists them, and what else the relay tells of the page once it is drawn. Everything
// here comes from the author's page through the relay, so it is read as untrusted text: an id of the place form, a heading made printable, an option that is only a key to look up.

/** A place of the page: the id of its element and the words of its heading. */
export interface Place {
  id: string
  heading: string
}

/** The form of a place's id: the relay lists no other, and a comment's line names no other. */
export const PLACE_ID = /^[A-Za-z0-9][A-Za-z0-9_-]{0,99}$/

/** The most places one page has, and the longest heading and option key the relay says. The relay's copies are pinned to these by a test. */
export const MOST_PLACES = 50
export const MOST_HEADING = 200
export const MOST_OPTION = 200

/** What the relay tells of the page once it is drawn. */
export type PageNews = { kind: 'places'; places: readonly Place[] } | { kind: 'picked'; id: string } | { kind: 'pickEnded' } | { kind: 'recommends'; option: string }

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value)

const lengthOf = (text: string): number => [...text].length

function placeOf(value: unknown): Place | undefined {
  if (!isRecord(value) || Object.keys(value).length !== 2) return undefined
  const { id, heading } = value
  if (typeof id !== 'string' || !PLACE_ID.test(id) || typeof heading !== 'string') return undefined
  const words = printable(heading).trim()
  return words === '' || lengthOf(words) > MOST_HEADING ? undefined : { id, heading: words }
}

/** The places in the relay's list, or none when the list is not one the relay makes (too many, an entry of another shape, an id twice): a list that is wrong in part is not trusted in part. */
export function placesFrom(json: string): readonly Place[] | undefined {
  let value: unknown
  try {
    value = JSON.parse(json)
  } catch {
    return undefined
  }
  if (!Array.isArray(value) || value.length > MOST_PLACES) return undefined
  const places = value.map(placeOf)
  if (places.some((place) => place === undefined)) return undefined
  const kept = places.filter((place): place is Place => place !== undefined)
  return new Set(kept.map((place) => place.id)).size === kept.length ? kept : undefined
}

const after = (data: string, word: string): string | undefined => (data.startsWith(word) ? data.slice(word.length) : undefined)

/** What a message of the relay tells, when it is one of the words about the page; anything else is none. A pick and a recommendation are checked against the page by who takes them. */
export function newsOf(data: string): PageNews | undefined {
  if (data === FROM_RELAY.pickEnded) return { kind: 'pickEnded' }
  const places = after(data, FROM_RELAY_ABOUT.places)
  if (places !== undefined) {
    const list = placesFrom(places)
    return list === undefined ? undefined : { kind: 'places', places: list }
  }
  const picked = after(data, FROM_RELAY_ABOUT.picked)
  if (picked !== undefined) return PLACE_ID.test(picked) ? { kind: 'picked', id: picked } : undefined
  const option = after(data, FROM_RELAY_ABOUT.recommends)
  if (option === undefined || option === '' || lengthOf(option) > MOST_OPTION || printable(option) !== option) return undefined
  return { kind: 'recommends', option }
}
