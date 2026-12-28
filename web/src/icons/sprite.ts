import { FRAME_ICONS, ICON_NAMES, STATE_KINDS, iconId, stateId } from './names'

// What is made of the file of the icons (design/icons/icons.svg), apart from reading it: the build uses it to keep in the script only the drawings (`web/vite/iconSprite.ts`), and the tests use it on the whole file.

/** The `<symbol>` elements of a file, each as it is written. */
export const symbolsOf = (file: string): string[] => Array.from(file.matchAll(/<symbol\b[\s\S]*?<\/symbol>/g), (found) => found[0])

export const idOf = (symbol: string): string | undefined => /^<symbol\b[^>]*\bid="([^"]+)"/.exec(symbol)?.[1]

/** The ids the client draws: the adopted icons and the state marks. */
export const drawnIds = (): ReadonlySet<string> => new Set([...ICON_NAMES.map(iconId), ...STATE_KINDS.map(stateId)])

/** A symbol without its `<title>` and `<desc>`: they are the design's own words (the hover word in Japanese, the meaning in English), and the page says its words from the catalog, in the viewer's language. */
export const drawingOf = (symbol: string): string => symbol.replace(/<(title|desc)>[\s\S]*?<\/\1>\s*/g, '')

/** The sprite of a file: the drawings of the symbols that are drawn; a symbol that is not adopted is left out, so that using it draws nothing. */
export function spriteOf(file: string): string {
  const drawn = drawnIds()
  return symbolsOf(file)
    .filter((symbol) => {
      const id = idOf(symbol)
      return id !== undefined && drawn.has(id)
    })
    .map(drawingOf)
    .join('')
}

/** The two parts of a sprite, which hold each drawing once: what the script every page loads draws itself, and what the pages draw, with the state marks. */
export function partsOf(sprite: string): { frame: string; pages: string } {
  const frame = new Set<string | undefined>(FRAME_ICONS.map(iconId))
  const symbols = symbolsOf(sprite)
  return { frame: symbols.filter((symbol) => frame.has(idOf(symbol))).join(''), pages: symbols.filter((symbol) => !frame.has(idOf(symbol))).join('') }
}
