import { shownCount } from '@/shared/lib/navCount'
import { AlertMark } from '@/shared/ui/alert-mark'
import './pageRows.css'

/** What stands at the end of a page's row for what the viewer has to do there: how many things wait, that something is missing, or that something is wrong. */
export interface RowMarkOf {
  /** The row it stands on. */
  id: string
  /** How many wait; left out for what is not counted. */
  count?: number
  /** Something is wrong, and not only missing: it has the mark of what is wrong. */
  isWrong?: boolean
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
      {mark.isWrong ? (
        <span className="page-row-wrong">
          <AlertMark />
        </span>
      ) : (
        <span className="page-row-mark" aria-hidden="true">
          {mark.count === undefined ? '!' : shownCount(mark.count)}
        </span>
      )}
      <span className="sr-only">{mark.label}</span>
    </>
  )
}
