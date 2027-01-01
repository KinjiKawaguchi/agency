import { useState } from 'react'
import { holderNamed, WhoCard } from '@/entities/participant'
import { useI18n } from '@/i18n'
import { Face } from '@/entities/person'
import { PlainButton } from '@/shared/ui/plain-button'
import { SeatCircle } from '../SeatCircle'
import type { BlockedRow } from './blockedOf'
import '@/i18n/areas/unitParticipants'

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
    <>
      <ul className="unit-blocked-list" aria-label={words.title}>
        {shown.map(({ org, team, item, label, blocked }) => {
          const assignee = item.assignee ?? words.unassigned
          return (
            // Stryker disable next-line StringLiteral: the key of a list item, which no behaviour reads.
            <li key={`${org}/${team}/${item.ref}`}>
              {item.assignee === undefined ? <SeatCircle size={28} /> : <Face label={item.assignee} kind="agent" size="sm" />}
              <div>
                <strong>{item.title}</strong>
                <span className="muted">
                  <span className="mono ref">{item.ref}</span>{' '}
                  {item.assignee === undefined ? (
                    assignee
                  ) : (
                    <WhoCard isPressed side="bottom" who={holderNamed(org, team, item.assignee, label)}>
                      {item.assignee}
                    </WhoCard>
                  )}{' '}
                  · {label}
                  {` · ${words.reasons[blocked.reason]} ${words.since(fmt.shortDate(blocked.since))}`}
                </span>
              </div>
            </li>
          )
        })}
      </ul>
      {rows.length > shown.length ? (
        <PlainButton look="outline" onClick={() => setIsExpanded(true)}>
          {words.more(rows.length - shown.length)}
        </PlainButton>
      ) : null}
    </>
  )
}
