import { printable } from '@/shared/printable'
import { FROM_RELAY, FROM_RELAY_ABOUT } from '../ui/page/relayWords'
import { PLACE_ID, type Place } from '../../../shared/lib/placeId'
import { selectionFrom, type PageSelection } from './selection'

// The places of a request's page (docs/glossary.md, "Place"; docs/request-page-guide.md, "Named places") as the relay lists them, and what else the relay tells of the page once it is drawn. Everything
// here comes from the author's page through the relay, so it is read as untrusted text: an id of the place form, a heading made printable, an option that is only a key to look up.

export { PLACE_ID, type Place } from '../../../shared/lib/placeId'

/** The most places one page has, and the longest heading and option key the relay says. The relay's copies are pinned to these by a test. */
export const MOST_PLACES = 50
export const MOST_HEADING = 200
export const MOST_OPTION = 200
/** The farthest a place's box may reach, in CSS pixels either way: the relay's copy is pinned to it by a test. */
export const MOST_EDGE = 100_000

/** Where a listed place is drawn in the page's frame, in whole CSS pixels from the frame's top left corner, as the relay says it: the app draws the place's pins by it, and nothing else. */
export interface PlaceBox {
  id: string
  left: number
  top: number
  width: number
  height: number
}

/** What the relay tells of the page once it is drawn. */
export type PageNews = { kind: 'places'; places: readonly Place[] } | { kind: 'picked'; id: string } | { kind: 'pickEnded' } | { kind: 'recommends'; option: string } | { kind: 'boxes'; boxes: readonly PlaceBox[] } | ({ kind: 'selection' } & PageSelection)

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

const isEdge = (value: unknown): value is number => typeof value === 'number' && Number.isInteger(value) && Math.abs(value) <= MOST_EDGE

function boxOf(value: unknown): PlaceBox | undefined {
  if (!Array.isArray(value) || value.length !== 5) return undefined
  const [id, left, top, width, height] = value as unknown[]
  if (typeof id !== 'string' || !PLACE_ID.test(id) || !isEdge(left) || !isEdge(top) || !isEdge(width) || !isEdge(height) || width < 0 || height < 0) return undefined
  return { id, left, top, width, height }
}

/** The boxes in the relay's word, or none when it is not one the relay makes (too many, an entry of another shape, a number out of bounds, an id twice): a list wrong in part is not trusted in part. */
export function boxesFrom(json: string): readonly PlaceBox[] | undefined {
  let value: unknown
  try {
    value = JSON.parse(json)
  } catch {
    return undefined
  }
  if (!Array.isArray(value) || value.length > MOST_PLACES) return undefined
  const boxes = value.map(boxOf)
  if (boxes.some((box) => box === undefined)) return undefined
  const kept = boxes.filter((box): box is PlaceBox => box !== undefined)
  return new Set(kept.map((box) => box.id)).size === kept.length ? kept : undefined
}

const after = (data: string, word: string): string | undefined => (data.startsWith(word) ? data.slice(word.length) : undefined)

/** What a message of the relay tells, when it is one of the words about the page; anything else is none. A pick and a recommendation are checked against the page by who takes them. */
export function newsOf(data: string): PageNews | undefined {
  if (data === FROM_RELAY.pickEnded) return { kind: 'pickEnded' }
  if (data.startsWith(FROM_RELAY_ABOUT.selection)) {
    const selected = selectionFrom(data.slice(FROM_RELAY_ABOUT.selection.length))
    return selected === undefined ? undefined : { kind: 'selection', ...selected }
  }
  const places = after(data, FROM_RELAY_ABOUT.places)
  if (places !== undefined) {
    const list = placesFrom(places)
    return list === undefined ? undefined : { kind: 'places', places: list }
  }
  const boxes = after(data, FROM_RELAY_ABOUT.boxes)
  if (boxes !== undefined) {
    const list = boxesFrom(boxes)
    return list === undefined ? undefined : { kind: 'boxes', boxes: list }
  }
  const picked = after(data, FROM_RELAY_ABOUT.picked)
  if (picked !== undefined) return PLACE_ID.test(picked) ? { kind: 'picked', id: picked } : undefined
  const option = after(data, FROM_RELAY_ABOUT.recommends)
  if (option === undefined || option === '' || lengthOf(option) > MOST_OPTION || printable(option) !== option) return undefined
  return { kind: 'recommends', option }
}
