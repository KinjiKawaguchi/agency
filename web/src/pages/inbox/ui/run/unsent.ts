import { onDemand } from '@/shared/lib/loading'

/** That answers were held back as the page went away, and were not sent. */
export const unsentNotice = onDemand(async () => (await import('./UnsentNotice')).UnsentNotice)

/** Where this tab keeps the titles of the requests whose answers are held back, so that a page that was reloaded can say that they were not sent. Nothing of the answers themselves is in it. */
const KEY = 'agency.heldAnswers'

const isTitles = (value: unknown): value is readonly string[] => Array.isArray(value) && value.every((one) => typeof one === 'string')

/** Keeps the titles of what is held back now; none take the note away. A store that is full or blocked keeps nothing, and then nothing is said after a reload. */
export function keepHeld(titles: readonly string[]): void {
  try {
    if (titles.length === 0) window.sessionStorage.removeItem(KEY)
    else window.sessionStorage.setItem(KEY, JSON.stringify(titles))
  } catch {
    // Nothing is lost by it: an answer that was not sent leaves its request open.
  }
}

/** The titles that an earlier page of this tab held back when it went away, once: they are not kept after this. */
export function takeUnsent(): readonly string[] {
  try {
    const kept: unknown = JSON.parse(window.sessionStorage.getItem(KEY) ?? '[]')
    window.sessionStorage.removeItem(KEY)
    return isTitles(kept) ? kept : []
  } catch {
    return []
  }
}
