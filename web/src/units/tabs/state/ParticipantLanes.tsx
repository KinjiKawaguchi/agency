import { useI18n } from '../../../i18n'
import { Icon } from '../../../icons/Icon'
import { Loading, Skeleton } from '../../../shared/Skeleton'
import { ParticipantMark } from '../../../icons/StateMark'
import { TalkToParticipant } from '../../../talk/TalkTo'
import type { Presence } from '../../../people/state'
import type { ParticipantRow, UnitParticipants } from './participants'
import '../../../i18n/areas/unitParticipants'

/** The mark of a row: the state the team gives, which is the participant's own, whatever lane the viewer's turn puts them in; a state not known is the bare icon. */
function Mark({ row }: { row: ParticipantRow }) {
  const who = row.person.kind === 'agent' ? 'agent' : 'person'
  return row.person.state === 'unknown' ? <Icon name={who} /> : <ParticipantMark who={who} kind={row.person.state} />
}

function Row({ row, isTeamShown }: { row: ParticipantRow; isTeamShown: boolean }) {
  const { t, fmt } = useI18n()
  const words = t.unitParticipants
  const { person } = row
  // A participant not running has no time, and one whose state is not known has none to say it since.
  const since = person.state === 'away' || person.state === 'unknown' ? undefined : person.since
  return (
    <li className="us-agent">
      <Mark row={row} />
      <div className="us-agent-body">
        <span className="us-name">
          {person.label}
          {since === undefined ? null : <span className="muted us-time" title={words.since(fmt.dateTime(since))}> {fmt.short(since, t.time.justNow)}</span>}
          {isTeamShown ? <span className="us-tag">{row.label}</span> : null}
        </span>
        {person.status === '' ? null : <span className="muted us-note-line">{person.status}</span>}
      </div>
      <TalkToParticipant org={row.org} team={row.team} talkWith={person.talkWith} className="us-talk" isIcon />
    </li>
  )
}

/**
 * The people and agents of the unit by what they are doing: one lane for each state somebody is in, the ones who wait for the viewer's answer first. A lane with nobody is not drawn,
 * and a unit none of whose teams lists anyone says so, once the teams that could be read have been.
 */
export function ParticipantLanes({ participants, isTeamShown }: { participants: UnitParticipants; isTeamShown: boolean }) {
  const { t } = useI18n()
  const words = t.unitParticipants
  const { lanes, isComplete, teams } = participants
  // A team still being read has its place in the lanes as bars, and is never taken for nobody: "nobody" is what a read team that lists no one says.
  const isReading = teams.some((line) => line.status === 'loading')
  if (lanes.length === 0 && !isReading) return isComplete ? <p className="muted">{words.none}</p> : null
  return (
    <>
      {lanes.map(({ presence, rows }) => (
        <div key={presence} className={`us-lane lane-${presence satisfies Presence}`}>
          <div className="us-lane-h">{words.lanes[presence]}</div>
          <ul className="us-agents" aria-label={words.lanes[presence]}>
            {rows.map((row) => (
              // Stryker disable next-line StringLiteral: the key of a list item, which no behaviour reads.
              <Row key={`${row.org}/${row.team}/${row.person.id}`} row={row} isTeamShown={isTeamShown} />
            ))}
          </ul>
        </div>
      ))}
      {isReading ? (
        <Loading>
          <div className="us-reading">
            <Skeleton kind="short" />
            <Skeleton />
            <Skeleton kind="short" />
            <Skeleton />
          </div>
        </Loading>
      ) : null}
    </>
  )
}
