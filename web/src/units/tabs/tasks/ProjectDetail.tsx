import { useI18n } from '../../../i18n'
import { Gauge } from '../../../shared/Gauge'
import { DetailShell, Property } from './DetailShell'
import { PriorityIcon, StateIcon, priorityWord } from './icons'
import { TaskList } from './TaskList'
import { progressOf, shortTitle, tasksOfProject, type Project, type Task } from './taskModel'
import '../../../i18n/areas/unitTasks'

interface ProjectDetailProps {
  project: Project
  /** Every task of the unit: those of the project are drawn in groups by state. */
  tasks: readonly Task[]
  /** The name of the team that answers for the project, as the unit shows it; the team of each task is named in the list only where tasks come from more than one team. */
  teamName: string
  teamNameOf: ((team: string) => string) | undefined
  selected: string | undefined
  onOpenTask: (key: string) => void
  /** What the way back is called: the tab, or the project the task was opened from. */
  backTo: string
  onClose: () => void
}

/** The detail of a project: how far it is, the tasks of it by state, and its properties. Its aim has no place yet, and says so. */
export function ProjectDetail({ project, tasks, teamName, teamNameOf, selected, backTo, onOpenTask, onClose }: ProjectDetailProps) {
  const { t, fmt } = useI18n()
  const text = t.unitTasks.detail
  const { epic } = project
  const title = shortTitle(epic.title)
  const { done, total } = progressOf(epic)
  const own = tasksOfProject(tasks, project.key)
  return (
    <DetailShell
      onClose={onClose}
      backTo={backTo}
      body={
        <>
          <p className="ut-ref">{epic.ref}</p>
          <h2>{title}</h2>
          <p className="muted">{text.textOnBoard}</p>
          <Gauge label={text.progress(fmt.integer(done), fmt.integer(total))} value={done} end={total} startLabel="0" endLabel={text.progressEnd(fmt.integer(total))} />
          <p className="ut-tally">{text.tally(fmt.integer(done), fmt.integer(total - done))}</p>
          {own.length === 0 ? <p className="muted">{text.noTasks}</p> : <TaskList tasks={own} teamName={teamNameOf} selected={selected} onSelect={onOpenTask} />}
        </>
      }
      properties={
        <>
          <Property name={text.state}>
            <StateIcon state={epic.status} /> {t.unitTasks.states[epic.status]}
          </Property>
          <Property name={text.priority}>
            <PriorityIcon priority={epic.effectivePriority} /> {t.unitTasks.priorities[priorityWord(epic.effectivePriority)]}
          </Property>
          <Property name={text.lead}>
            <span className="ut-tag">{epic.assignee ?? t.unitTasks.row.unassigned}</span>
          </Property>
          <Property name={text.team}>{teamName}</Property>
          <Property name={text.aim}>{text.noAim}</Property>
        </>
      }
    />
  )
}
