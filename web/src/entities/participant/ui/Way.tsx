import type { ReactNode } from 'react'
import './participant.css'

/** The most names on one line. A longer way keeps the first and the last two. */
const MOST_NAMES = 3
const STEP = ' › '

/**
 * Where a team is in the organization, on one line, from the top down to the team itself. Where there is no room the names above are cut first, and the team's own name is
 * the last to go. The title has the whole way.
 */
export function Way({ way, more }: { way: readonly string[]; more?: ReactNode }) {
  const above = way.slice(0, -1)
  const isShortened = way.length > MOST_NAMES
  const shown = isShortened ? [...above.slice(0, 1), '…', ...above.slice(-1)] : above
  const hasMore = isShortened && more !== undefined
  return (
    <span className="participant-way" title={hasMore ? undefined : way.join(STEP)}>
      {hasMore ? (
        <>
          <span className="participant-way-above">{above[0]}</span>
          <span className="participant-way-step">›</span>
          {more}
          <span className="participant-way-step">›</span>
          <span className="participant-way-above">{above.at(-1)}</span>
          <span className="participant-way-step">›</span>
        </>
      ) : shown.length === 0 ? null : (
        <>
          <span className="participant-way-above">{shown.join(STEP)}</span>
          <span className="participant-way-step">›</span>
        </>
      )}
      <span className="participant-way-end">{way.at(-1)}</span>
    </span>
  )
}
