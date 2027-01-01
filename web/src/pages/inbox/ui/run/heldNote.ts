import { heldKeyOf, readHeld } from './unsent'

/** Keeps the titles of what an account has held back or is signing now; none take the note away. A store that is full or blocked keeps nothing, and then nothing is said after a reload. */
export function keepHeld(account: string, titles: readonly string[]): void {
  try {
    if (titles.length === 0) window.sessionStorage.removeItem(heldKeyOf(account))
    else window.sessionStorage.setItem(heldKeyOf(account), JSON.stringify(titles))
  } catch {
    // Nothing is lost by it: an answer that was not sent leaves its request open.
  }
}

/** Takes one answer out of the note of its account, by its title: it was sent, or it was said that it was not. */
export function forgetHeld(account: string, title: string): void {
  const titles = readHeld(account)
  const index = titles.indexOf(title)
  if (index !== -1) keepHeld(account, titles.filter((_, position) => position !== index))
}
