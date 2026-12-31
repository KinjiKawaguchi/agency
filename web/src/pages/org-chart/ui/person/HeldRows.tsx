import { Link } from '@tanstack/react-router'
import type { ChartMember } from '@/api/clientApi'
import type { ShownTicket } from '@/api/ticketsAnswers'
import { branchesOfProject, PriorityIcon, progressOf, shortTitle, StateIcon, type Branches, type Task, type heldBy } from '@/entities/task'
import { useI18n } from '@/i18n'
import { Face } from '@/entities/person'
import { ProgressRing } from '@/shared/ui/progress-ring'
import '@/shared/ui/lineage.css'
import '@/i18n/areas/unitPerson'
import '@/i18n/areas/unitTasks'

type Held = ReturnType<typeof heldBy>
type Progress = ReturnType<typeof progressOf>
type Place = { org: string; member: string; via: string | undefined; holder: ChartMember | undefined }

export default function HeldRows({ held, place }: { held: Held; place: Place }) {
  return held.groups.map((group) => <HeldGroup key={group.project === undefined ? 'no-project' : `project:${group.project.key}`} group={group} board={held.board} place={place} />)
}

/** The direct children reported by the board, including those the member does not hold. */
function progressByParent(tickets: readonly ShownTicket[]): ReadonlyMap<string, Progress> {
  const counts = new Map<string, Progress>()
  for (const ticket of tickets) {
    if (ticket.parent === undefined) continue
    const previous = counts.get(ticket.parent)
    const done = Number(ticket.status === 'done')
    counts.set(ticket.parent, previous === undefined ? { done, total: 1 } : { done: previous.done + done, total: previous.total + 1 })
  }
  return counts
}

function HeldGroup({ group, board, place }: { group: Held['groups'][number]; board: Held['board']; place: Place }) {
  const { t, fmt } = useI18n()
  const project = board.projects.find(({ key }) => key === group.project?.key)
  if (project === undefined) return <div className="person-held-group">
    <h4>{t.unitPerson.held.noProject}</h4>
    <HeldTree tasks={group.tasks} place={place} />
  </div>
  const { key, epic } = project
  const branches = branchesOfProject(project, board.tasks.filter((task) => task.project?.key === key), group.tasks)
  const root = branches.get(key)
  const { done, total } = progressOf(epic)
  const priority = epic.effectivePriority ?? epic.priority
  return <ul className="lineage">
    <li>
      <div className="lineage-row">
        <StateIcon state={epic.status} />
        <h4 className="lineage-title">{shortTitle(epic.title)}</h4>
        <ProgressRing done={done} total={total} label={t.unitTasks.row.under(fmt.integer(done), fmt.integer(total))} />
        {priority === undefined ? null : <PriorityIcon priority={priority} isFromParent={epic.priority === undefined} />}
      </div>
      {root === undefined ? null : <HeldTree tasks={root} branches={branches} progress={progressByParent(epic.children)} place={place} />}
    </li>
  </ul>
}

interface HeldTreeProps {
  tasks: readonly (Task & { isContext?: boolean })[]
  branches?: Branches | undefined
  progress?: ReadonlyMap<string, Progress> | undefined
  place: Place
}

function HeldTree({ tasks, branches, progress, place }: HeldTreeProps) {
  const { t, fmt } = useI18n()
  const { org, member, via, holder } = place
  return (
    <ul className="lineage">
      {tasks.map(({ key, team, ticket, isContext }) => {
        const children = branches?.get(key)
        const count = children === undefined ? undefined : progress?.get(ticket.ref)
        const priority = ticket.effectivePriority ?? ticket.priority
        return (
          <li key={key} data-own={!isContext || undefined}>
            <div className="lineage-row">
              <StateIcon state={ticket.status} />
              <Link className="lineage-title person-held-task" to="/org/{-$org}/{-$unit}" params={{ org, unit: team }}
                search={{ tab: 'tasks', task: key, heldBy: member, via }}>
                {shortTitle(ticket.title)}
              </Link>
              {count === undefined ? null : (
                <ProgressRing done={count.done} total={count.total} label={t.unitTasks.row.under(fmt.integer(count.done), fmt.integer(count.total))} />
              )}
              {priority === undefined ? null : <PriorityIcon priority={priority} isFromParent={ticket.priority === undefined} />}
              {ticket.assignee === undefined ? null : (
                <span className="lineage-holder">
                  {isContext || holder === undefined ? ticket.assignee : <Face label={holder.label} kind={holder.kind === 'agent' ? 'agent' : 'human'} size="xs" />}
                </span>
              )}
            </div>
            {children === undefined ? null : <HeldTree tasks={children} branches={branches} progress={progress} place={place} />}
          </li>
        )
      })}
    </ul>
  )
}
