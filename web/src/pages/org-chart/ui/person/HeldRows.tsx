import { Link } from '@tanstack/react-router'
import type { ChartMember } from '@/api/clientApi'
import { branchesOfProject, progressOf, shortTitle, StateIcon, type Branches, type Task, type heldBy } from '@/entities/task'
import { useI18n } from '@/i18n'
import { Face } from '@/people/Face'
import { ProgressRing } from '@/shared/ui/progress-ring'
import '@/shared/ui/lineage.css'
import '@/i18n/areas/unitPerson'
import '@/i18n/areas/unitTasks'

type Held = ReturnType<typeof heldBy>
type Place = { org: string; member: string; via: string | undefined; holder: ChartMember | undefined }

export default function HeldRows({ held, place }: { held: Held; place: Place }) {
  return held.groups.map((group) => <HeldGroup key={group.project?.key ?? ''} group={group} board={held.board} place={place} />)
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
  const { done, total } = progressOf(epic)
  return <ul className="lineage">
    <li>
      <div className="lineage-row">
        <StateIcon state={epic.status} />
        <h4 className="lineage-title">{shortTitle(epic.title)}</h4>
        <ProgressRing done={done} total={total} label={t.unitTasks.row.under(fmt.integer(done), fmt.integer(total))} />
      </div>
      <HeldTree tasks={branches.get(key) ?? []} branches={branches} place={place} />
    </li>
  </ul>
}

function HeldTree({ tasks, branches, place }: { tasks: readonly (Task & { isContext?: boolean })[]; branches?: Branches; place: Place }) {
  const { org, member, via, holder } = place
  return (
    <ul className="lineage">
      {tasks.map(({ key, team, ticket, isContext }) => (
        <li key={key} data-own={!isContext || undefined}>
          <div className="lineage-row">
            <StateIcon state={ticket.status} />
            <Link className="lineage-title person-held-task" to="/org/{-$org}/{-$unit}" params={{ org, unit: team }}
              search={{ tab: 'tasks', task: key, heldBy: member, via }}>
              {shortTitle(ticket.title)}
            </Link>
            {ticket.assignee === undefined ? null : (
              <span className="lineage-holder">
                {isContext || holder === undefined ? ticket.assignee : <Face label={holder.label} kind={holder.kind === 'agent' ? 'agent' : 'human'} size="xs" />}
              </span>
            )}
          </div>
          {branches?.has(key) ? <HeldTree tasks={branches.get(key) ?? []} branches={branches} place={place} /> : null}
        </li>
      ))}
    </ul>
  )
}
