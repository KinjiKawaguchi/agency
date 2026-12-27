import { shownCount } from '@/shared/lib/navCount'
import './pageRows.css'

/** What stands at the end of a page's row for what the viewer has to do there: how many things wait, or that something is missing. */
export interface RowMarkOf {
  /** The row it stands on. */
  id: string
  /** How many wait; left out for what is not counted. */
  count?: number
  /** How it is said aloud. */
  label: string
}

/** The mark at the end of a page's row; nothing where there is nothing to do. The space keeps it apart from the name when they are read aloud. */
export function RowMark({ row, marks }: { row: string; marks: readonly RowMarkOf[] }) {
  const mark = marks.find((one) => one.id === row)
  if (mark === undefined || mark.count === 0) return null
  return (
    <>
      {' '}
      <span className="page-row-mark" aria-hidden="true">
        {mark.count === undefined ? '!' : shownCount(mark.count)}
      </span>
      <span className="sr-only">{mark.label}</span>
    </>
  )
}
