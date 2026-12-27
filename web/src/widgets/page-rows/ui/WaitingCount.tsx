import { shownCount } from '@/shared/lib/navCount'
import './pageRows.css'

/** How many things wait on a page, and how that is said aloud. */
export interface RowCount {
  /** The row it stands on. */
  id: string
  count: number
  label: string
}

/** The count at the end of a page's row; nothing where nothing waits. The space keeps it apart from the name when they are read aloud. */
export function WaitingCount({ row, waiting }: { row: string; waiting: RowCount | undefined }) {
  if (waiting === undefined || waiting.id !== row || waiting.count === 0) return null
  return (
    <>
      {' '}
      <span className="page-row-count" aria-hidden="true">
        {shownCount(waiting.count)}
      </span>
      <span className="sr-only">{waiting.label}</span>
    </>
  )
}
