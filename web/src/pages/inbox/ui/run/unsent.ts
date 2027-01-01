import { onDemand } from '@/shared/lib/loading'
import { signingNow } from './signing'

/** That answers were held back as the page went away, and were not sent. */
export const unsentNotice = onDemand(async () => (await import('./UnsentNotice')).UnsentNotice)

/** Where this tab keeps the titles of the requests whose answers are held back, so that a page that was reloaded can say that they were not sent. Nothing of the answers themselves is in it. */
export const HELD_KEY = 'agency.heldAnswers'

const isTitles = (value: unknown): value is readonly string[] => Array.isArray(value) && value.every((one) => typeof one === 'string')

/** The titles that an earlier page of this tab held back when it went away, once: they are not kept after this. While this page signs an answer itself, the note is its own, and is for a reload. */
export function takeUnsent(): readonly string[] {
  if (signingNow().length > 0) return []
  const titles = readHeld()
  if (titles.length > 0) window.sessionStorage.removeItem(HELD_KEY)
  return titles
}

export function readHeld(): readonly string[] {
  try {
    const kept: unknown = JSON.parse(window.sessionStorage.getItem(HELD_KEY) ?? '[]')
    return isTitles(kept) ? kept : []
  } catch {
    return []
  }
}
