import type { DeskItem } from '@/entities/request'
import { RequestLine } from '@/entities/request-link'
import { useI18n } from '@/i18n'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { PlainButton } from '@/shared/ui/plain-button'
import { DetailShell, Property, type WaysOut } from './DetailShell'
import { StateIcon, type Project, type Task } from '@/entities/task'
import { HolderName } from './HolderName'
import { BlockedMark } from './BlockedMark'
import { PriorityRow } from './PriorityRow'
import { eventsOf, isNotReported, useTeamEvents } from './useTaskEvents'
import '@/i18n/areas/unitTasks'

interface DetailProps {
  requests: readonly DeskItem[] | undefined
  org: string
  task: Task
  /** The project of the task, when it has one and it is one the unit shows. */
  project: Project | undefined
  /** The name of the team that answers for the task, as the unit shows it. */
  teamName: string
  onOpenProject: (key: string) => void
  ways: WaysOut
}

/** What the board gives of a task: it never reads the text of the issue, which is on the board. The text says so, and what happened to the task lately. */
export function TaskDetail({ requests, org, task, project, teamName, onOpenProject, ways }: DetailProps) {
  const { t } = useI18n()
  const text = t.unitTasks.detail
  const { ticket } = task
  const related = requests?.filter((item) => item.view.org === org && item.request.issue === ticket.ref)
  return (
    <DetailShell
      ways={ways}
      reference={ticket.ref}
      title={ticket.title}
      properties={
        <>
          <Property name={text.state}>
            <StateIcon state={ticket.status} /> {t.unitTasks.states[ticket.status]}
            <BlockedMark ticket={ticket} />
          </Property>
          <Property name={text.priority}>
            <PriorityRow org={org} team={task.team} ticket={ticket} isInProject={task.project !== undefined} />
          </Property>
          <Property name={text.assignee}>
            <HolderName org={org} team={task.team} teamName={teamName} holder={ticket.assignee} />
          </Property>
          <Property name={text.project}>
            {project === undefined ? (
              text.none
            ) : (
              <PlainButton look="bare" className="ut-link" onClick={() => onOpenProject(project.key)}>
                {task.project?.title}
              </PlainButton>
            )}
          </Property>
          <Property name={text.team}>{teamName}</Property>
          {ticket.points === undefined ? null : <Property name={text.points}>{ticket.points}</Property>}
          <Property name={text.pullRequests}>{ticket.pullRequests.length === 0 ? text.noPullRequests : <OpenPullRequests count={ticket.pullRequests.length} />}</Property>
        </>
      }
    >
      <p className="muted">{text.textOnBoard}</p>
      {related?.map((item) => <RequestLine key={item.key} item={item} />)}
      <TaskEvents org={org} team={task.team} reference={ticket.ref} />
    </DetailShell>
  )
}

function OpenPullRequests({ count }: { count: number }) {
  const { t, fmt } = useI18n()
  return <>{t.unitTasks.detail.openPullRequests(fmt.integer(count))}</>
}

/**
 * What happened to the task in the last six hours, newest first; the words are the board's. "Nothing has happened" is said only of an answer the node gave whole: while it
 * has not answered there is a placeholder, a read that failed says so, and a cut answer says it is cut (the newest events may be the ones it left out).
 */
function TaskEvents({ org, team, reference }: { org: string; team: string; reference: string }) {
  const { t, fmt } = useI18n()
  const text = t.unitTasks.detail
  const events = useTeamEvents(org, team)
  return (
    <section className="ut-events" aria-label={text.activity}>
      <h3>{text.activity}</h3>
      {events.status === 'loading' ? (
        <Loading quiet>
          <Skeleton />
        </Loading>
      ) : events.status === 'unreadable' ? (
        <p className="muted" role="status">{isNotReported(events) ? text.activityNotReported : text.activityUnavailable}</p>
      ) : (
        <EventList
          events={eventsOf(events.status === 'complete' ? events.value : events.readSoFar, reference)}
          isCut={events.status === 'partial'}
          fmt={fmt}
        />
      )}
    </section>
  )
}

function EventList({ events, isCut, fmt }: { events: ReturnType<typeof eventsOf>; isCut: boolean; fmt: ReturnType<typeof useI18n>['fmt'] }) {
  const { t } = useI18n()
  const text = t.unitTasks.detail
  // A cut answer (the node gives the oldest first, up to a limit) is not read as nothing having happened: the newest may be among what was left out.
  if (events.length === 0) return <p className="muted">{isCut ? text.activityCut : text.noActivity}</p>
  return (
    <>
      <ul>
        {events.map((event) => (
          <li key={event.id}>
            <time dateTime={event.at}>{fmt.relative(event.at, t.time.justNow)}</time>{' '}
            {event.kind === 'itemAdded'
              ? text.event.itemAdded(event.assignee)
              : event.kind === 'statusChanged'
                ? text.event.statusChanged(t.unitTasks.states[event.from], t.unitTasks.states[event.to]) /* shown-ok(status): the states of a work item are words of the node, drawn through the table of states */
                : event.kind === 'prOpened'
                  ? text.event.prOpened(event.by)
                  : text.event.prMerged(event.by)}
          </li>
        ))}
      </ul>
      {isCut ? <p className="muted">{text.activityCut}</p> : null}
    </>
  )
}
