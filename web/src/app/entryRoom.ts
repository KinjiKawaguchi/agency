/** How many rows stand under an entry of the main menu before a press brings more. */
export const FIRST_ROWS = 3

/** How many lines the rows take under their entry: the first few, and the last one that brings the rest. */
export const linesOf = (count: number): number => Math.min(count, FIRST_ROWS + 1)

/** The lines held under an entry in a browser that has not shown the menu yet: the inbox usually has some, and talk only with new replies. */
const atFirst = (entry: string): number => (entry === 'desk' ? FIRST_ROWS : 0)

const keyOf = (entry: string): string => `agency.menu.lines.${entry}`

/** How many lines stood under an entry the last time they were known, so that their room can be held while they are read again. */
export function keptLines(entry: string): number {
  try {
    const kept = window.localStorage.getItem(keyOf(entry))
    return kept !== null && /^\d$/.test(kept) ? linesOf(Number(kept)) : atFirst(entry)
  } catch {
    return atFirst(entry)
  }
}

export function keepLines(entry: string, lines: number): void {
  try {
    window.localStorage.setItem(keyOf(entry), String(lines))
  } catch {
    // Storage can be refused; the next load then holds the room of a first visit.
  }
}
