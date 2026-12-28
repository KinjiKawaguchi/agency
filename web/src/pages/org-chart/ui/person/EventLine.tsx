import type { ActivityEvent } from '@/api/activityApi'
import { useI18n } from '@/i18n'
import { printable } from '@/shared/printable'
import '@/i18n/areas/unitState'

/** What one event says: who wrote to whom, or what became of which work. */
export function EventLine({ event }: { event: ActivityEvent }) {
  const { t } = useI18n()
  const words = t.unitState.flow
  const status = t.unitState.status
  switch (event.kind) {
    case 'message':
      return (
        <>
          <strong>{words.from(printable(event.from), printable(event.to))}</strong>
          {event.summary === '' ? <span className="muted"> {words.messageTo}</span> : <span className="person-event-text">{event.summary}</span>}
        </>
      )
    case 'statusChanged':
      return (
        <>
          {words.changed(event.ref, status[event.from /* shown-ok(status): a state of a work item, not a name */], status[event.to /* shown-ok(status): as above */])}
          <span className="person-event-text">{event.title}</span>
        </>
      )
    case 'itemAdded':
      return (
        <>
          {event.assignee === undefined ? words.added(event.ref) : words.addedFor(event.ref, printable(event.assignee))}
          <span className="person-event-text">{event.title}</span>
        </>
      )
    case 'prOpened':
      return (
        <>
          {words.opened(event.ref)}
          <span className="person-event-text">{event.title}</span>
        </>
      )
    case 'prMerged':
      return (
        <>
          {words.merged(event.ref)}
          <span className="person-event-text">{event.title}</span>
        </>
      )
  }
}
