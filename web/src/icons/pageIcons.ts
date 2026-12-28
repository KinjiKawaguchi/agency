import { loadOnce } from '@/shared/lib/loadOnce'

let drawings = ''
const told = new Set<() => void>()

/** The drawings that came with the pages; none until their file is here. */
export const pageDrawings = (): string => drawings

export function onPageDrawings(one: () => void): () => void {
  told.add(one)
  return () => void told.delete(one)
}

/**
 * Asks for the drawings that only the pages use, once however many ask. The app asks for them as it starts, beside the first page's own files, and a page is drawn once they are here
 * (shared/lib/lazyPage.tsx), so that no button of it stands without its picture.
 */
export const fetchPageIcons = loadOnce(async () => {
  drawings = (await import('./pageDrawings')).drawings
  for (const one of told) one()
})
