import type { ActivityEvent } from '../../../api/activityApi'
import { useI18n } from '../../../i18n'
import type { TaggedEvent } from '../../../live/stream'
import { printable } from '../../../shared/printable'
import { Loading, Skeleton } from '../../../shared/Skeleton'
import '../../../i18n/areas/unitState'

/** How many of the newest events show. */
const SHOWN = 40

interface Props {
  events: readonly TaggedEvent[]
  /** The label of each team by `org/team`, for the tag a unit of several teams puts on each row. */
  teamLabels: ReadonlyMap<string, string>
  /** Some team's feed has not been read yet: an empty list is not yet "nothing happened". */
  isReading: boolean
  /** The labels of the teams that could not be read (failing, or a node that reports no activity): what they did is not told, which is not "nothing". */
  unread: readonly string[]
}

export function Line({ event }: { event: ActivityEvent }) {
  const { t } = useI18n()
  const words = t.unitState.flow
  const status = t.unitState.status
  switch (event.kind) {
    case 'message':
      return (
        <>
          <strong>{words.from(printable(event.from), printable(event.to))}</strong>
          {event.summary === '' ? <span className="muted"> {words.messageTo}</span> : <span className="us-text">{event.summary}</span>}
        </>
      )
    case 'statusChanged':
      return (
        <>
          {words.changed(event.ref, status[event.from /* shown-ok(status): a state of a work item, not a name */], status[event.to /* shown-ok(status): as above */])}
          <span className="us-text">{event.title}</span>
        </>
      )
    case 'itemAdded':
      return (
        <>
          {event.assignee === undefined ? words.added(event.ref) : words.addedFor(event.ref, printable(event.assignee))}
          <span className="us-text">{event.title}</span>
        </>
      )
    case 'prOpened':
      return (
        <>
          {words.opened(event.ref)}
          <span className="us-text">{event.title}</span>
        </>
      )
    case 'prMerged':
      return (
        <>
          {words.merged(event.ref)}
          <span className="us-text">{event.title}</span>
        </>
      )
  }
}

/** What happened in the unit's teams, newest first, the team named on a row only when there are several. */
export function FlowFeed({ events, teamLabels, isReading, unread }: Props) {
  const { t, fmt } = useI18n()
  const words = t.unitState.flow
  const shown = events.slice(-SHOWN).toReversed()
  const isMany = teamLabels.size > 1
  return (
    <div className="us-col">
      <div className="us-h">{words.title}</div>
      {shown.length === 0 && isReading ? (
        <Loading quiet>
          <Skeleton kind="box" />
        </Loading>
      ) : shown.length === 0 && unread.length === 0 ? (
        <p className="muted">{words.empty}</p>
      ) : (
        <ol className="us-feed">
          {shown.map(({ org, team, event }) => (
            <li key={`${org}/${team}/${event.id}`} className="us-row">
              <time className="muted us-time" dateTime={event.at}>
                {fmt.clock(event.at)}
              </time>
              <div className="us-body">
                {isMany ? <span className="us-tag">{teamLabels.get(`${org}/${team}`) ?? team /* stand-in-ok(routing): the label of a team the stream names, which is one of the unit's */}</span> : null}
                <Line event={event} />
              </div>
            </li>
          ))}
        </ol>
      )}
      {unread.length === 0 ? null : <p className="muted us-note">{words.unread(unread)}</p>}
    </div>
  )
}
