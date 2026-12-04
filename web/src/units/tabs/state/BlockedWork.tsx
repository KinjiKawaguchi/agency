import { useState } from 'react'
import { useI18n } from '../../../i18n'
import { Face } from '../../../people/Face'
import type { BlockedRow } from './participants'
import '../../../i18n/areas/unitParticipants'

/** How many rows are shown before the rest fold away. */
const ROWS_SHOWN = 8

/** The work that cannot move, with the reason and since when, as the team gives them; nothing is drawn when there is none. */
export function BlockedWork({ rows }: { rows: readonly BlockedRow[] }) {
  const { t, fmt } = useI18n()
  const words = t.unitParticipants.blocked
  const [isExpanded, setIsExpanded] = useState(false)
  if (rows.length === 0) return null
  const shown = isExpanded ? rows : rows.slice(0, ROWS_SHOWN)
  return (
    <div className="us-lane us-blocked">
      <div className="us-lane-h">{words.title}</div>
      <ul className="us-agents" aria-label={words.title}>
        {shown.map(({ org, team, item, label }) => {
          const assignee = item.assignee ?? words.unassigned
          return (
            // Stryker disable next-line StringLiteral: the key of a list item, which no behaviour reads.
            <li key={`${org}/${team}/${item.ref}`} className="us-agent">
              <Face label={assignee} kind="agent" size="sm" title={assignee} />
              <div className="us-agent-body">
                <span className="us-name">{item.title}</span>
                <span className="muted us-note-line">
                  <span className="mono ref">{item.ref}</span> {assignee} · {label}
                  {/* Stryker disable next-line ConditionalExpression: only work with a blocked entry is listed here (blockedWork), so the check is for the type. */}
                  {item.blocked === undefined ? null : ` · ${words.reasons[item.blocked.reason]} ${words.since(fmt.shortDate(item.blocked.since))}`}
                </span>
              </div>
            </li>
          )
        })}
      </ul>
      {rows.length > shown.length ? (
        <button className="fold-more" type="button" onClick={() => setIsExpanded(true)}>
          {words.more(rows.length - shown.length)}
        </button>
      ) : null}
    </div>
  )
}
