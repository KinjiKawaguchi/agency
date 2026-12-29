import { loadOnce } from '@/shared/lib/loadOnce'
import { askAgain } from '@/shared/lib/loading/askAgain'

let drawings = ''
const told = new Set<() => void>()

/** The drawings that came with the pages; none until their file is here. */
export const pageDrawings = (): string => drawings

export function onPageDrawings(one: () => void): () => void {
  told.add(one)
  return () => void told.delete(one)
}

/**
 * Asks for the drawings that only the pages use, once however many ask. The app asks for them as it starts, beside the first page's own files, and no page waits for them
 * (shared/lib/lazyPage.tsx): an icon keeps its box from the start, so nothing moves when its picture comes. A request that drops is made again by itself (`askAgain`);
 * where the last try fails too, the next page that is opened asks anew.
 */
export const fetchPageIcons = loadOnce(async () => {
  drawings = (await askAgain(() => import('./pageDrawings'))).drawings
  for (const one of told) one()
})
