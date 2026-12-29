import './participant.css'

/** The most names on one line. A longer way keeps the first and the last two. */
const MOST_NAMES = 3
const STEP = ' › '

/**
 * Where a team is in the organization, on one line, from the top down to the team itself. Where there is no room the names above are cut first, and the team's own name is
 * the last to go. The title has the whole way.
 */
export function Way({ way }: { way: readonly string[] }) {
  const above = way.slice(0, -1)
  const shown = way.length > MOST_NAMES ? [...above.slice(0, 1), '…', ...above.slice(-1)] : above
  return (
    <span className="participant-way" title={way.join(STEP)}>
      {shown.length === 0 ? null : (
        <>
          <span className="participant-way-above">{shown.join(STEP)}</span>
          <span className="participant-way-step">›</span>
        </>
      )}
      <span className="participant-way-end">{way.at(-1)}</span>
    </span>
  )
}
