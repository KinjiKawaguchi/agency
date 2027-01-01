import { HELD_KEY, readHeld } from './unsent'

/** Keeps the titles of what is held back or signed now; none take the note away. A store that is full or blocked keeps nothing, and then nothing is said after a reload. */
export function keepHeld(titles: readonly string[]): void {
  try {
    if (titles.length === 0) window.sessionStorage.removeItem(HELD_KEY)
    else window.sessionStorage.setItem(HELD_KEY, JSON.stringify(titles))
  } catch {
    // Nothing is lost by it: an answer that was not sent leaves its request open.
  }
}

/** Takes one answer out of the note, by its title: it was sent, or it was said that it was not. */
export function forgetHeld(title: string): void {
  const titles = readHeld()
  const index = titles.indexOf(title)
  if (index !== -1) keepHeld(titles.filter((_, position) => position !== index))
}
