/** How many rows stand under an entry of the main menu before a press brings the rest. */
export const FIRST_ROWS = 5

/** The most lines there are before a press: the first few, the open row behind them, and the last one that brings the rest. */
const MOST_LINES = FIRST_ROWS + 2

/** How many lines the rows take under their entry before a press. */
export function linesOf(rows: readonly { isOpen: boolean }[]): number {
  const drawn = rows.filter((row, at) => at < FIRST_ROWS || row.isOpen).length
  return rows.length > drawn ? drawn + 1 : drawn
}

/** The lines held under an entry in a browser that has not shown the menu yet: the inbox usually has a few requests, and talk only has rows with new replies. */
const atFirst = (entry: string): number => (entry === 'desk' ? 3 : 0)

const keyOf = (entry: string): string => `agency.menu.lines.${entry}`

/** How many lines stood under an entry the last time they were known, so that their room can be held while they are read again. */
export function keptLines(entry: string): number {
  try {
    const kept = window.localStorage.getItem(keyOf(entry))
    return kept !== null && /^\d$/.test(kept) ? Math.min(Number(kept), MOST_LINES) : atFirst(entry)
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
