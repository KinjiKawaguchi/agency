import { ProjectsWithProgress } from './progress/ProjectsProgress'
import type { OrgChart } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { Gauge } from '@/shared/Gauge'
import { AimProperty } from './AimProperty'
import { DetailShell, Property } from './DetailShell'
import { shortTitle, StateIcon, type Project, type Task } from '@/entities/task'
import { HolderName } from './HolderName'
import { PriorityRow } from './PriorityRow'
import { TaskList } from './TaskList'
import { progressOf, tasksOfProject } from './taskModel'
import '@/i18n/areas/unitTasks'

interface ProjectDetailProps {
  org: string
  /** The org's chart, as the page read it: the KPIs and the units' targets an aim is shown with. */
  chart: OrgChart
  /** The unit whose page it is. */
  unit: string
  project: Project
  /** Every task of the unit: those of the project are drawn in groups by state. */
  tasks: readonly Task[]
  /** The name of the team that answers for the project, as the unit shows it; the team of each task is named in the list only where tasks come from more than one team. */
  teamName: string
  teamNameOf: ((teams: readonly string[]) => string) | undefined
  selected: string | undefined
  onOpenTask: (key: string) => void
  /** What the way back is called: the tab, or the project the task was opened from. */
  backTo: string
  onClose: () => void
}

/** The detail of a project: how far it is, the tasks of it by state, and its properties, what it aims at among them. */
export function ProjectDetail({ org, chart, unit, project, tasks, teamName, teamNameOf, selected, backTo, onOpenTask, onClose }: ProjectDetailProps) {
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
          <ProjectsWithProgress org={org} projects={[project]} teams={[project.team]} teamName={teamNameOf} selected={undefined} onSelect={() => { }} detail fallback={<div className="ut-project-progress"><Gauge label={text.progress(fmt.integer(done), fmt.integer(total))} value={done} end={total} startLabel="0" endLabel={text.progressEnd(fmt.integer(total))} /></div>} />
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
            <PriorityRow org={org} team={project.team} ticket={epic} isInProject={false} />
          </Property>
          <Property name={text.lead}>
            <HolderName org={org} team={project.team} teamName={teamName} holder={epic.assignee} />
          </Property>
          <Property name={text.team}>{teamName}</Property>
          <Property name={text.aim}>
            <AimProperty org={org} chart={chart} team={project.team} epic={epic.ref} teamName={teamName} isTeamsPage={unit === project.team} />
          </Property>
        </>
      }
    />
  )
}
