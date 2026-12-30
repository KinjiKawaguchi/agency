import { MAX_MESSAGE_CHARACTERS } from '@/shared/messageLimit'
import { PLACE_ID } from '@/shared/lib/placeId'
import { printable } from '@/shared/printable'

/** The two quote marks also count toward the message length. The place line and any draft text are counted when the quote is offered. */
export const MOST_SELECTION = MAX_MESSAGE_CHARACTERS - 2

export interface PageSelection {
  placeId: string
  text: string
  left: number
  bottom: number
}

/** A compact JSON object from the relay. Only whole, printable selections can be offered as quotes. */
export function selectionFrom(json: string): PageSelection | undefined {
  if (json.length > 2 * MOST_SELECTION + 224) return undefined
  let value: unknown
  try {
    value = JSON.parse(json)
  } catch {
    return undefined
  }
  if (typeof value !== 'object' || value === null || Array.isArray(value) || Object.keys(value).length !== 4) return undefined
  const { placeId, text, left, bottom } = value as Record<string, unknown>
  if (typeof placeId !== 'string' || !PLACE_ID.test(placeId) || typeof text !== 'string') return undefined
  if (typeof left !== 'number' || !Number.isFinite(left) || typeof bottom !== 'number' || !Number.isFinite(bottom)) return undefined
  if (text.trim() === '' || [...text].length > MOST_SELECTION || /\p{Cs}/u.test(text) || printable(text) !== text) return undefined
  return { placeId, text, left, bottom }
}
