import { Fragment, type ReactNode } from 'react'
import { Gauge } from '@/shared/Gauge'
import { useI18n } from '@/i18n'
import { PlainButton } from '@/shared/ui/plain-button'
import { PriorityIcon, shortTitle, StateIcon, type Project } from '@/entities/task'
import { progressOf, projectRows } from './taskModel'
import '@/i18n/areas/unitTasks'

/** The projects of the unit by state and then priority, each with how many of its tasks are done, as a gauge that shows its whole. */
export function ProjectList({ projects, teamName, selected, onSelect, childrenOf }: { projects: readonly Project[]; teamName: ((teams: readonly string[]) => string) | undefined; selected: string | undefined; onSelect: (key: string) => void; childrenOf?: ((key: string) => ReactNode) | undefined }) {
  const { t, fmt } = useI18n()
  const heads = t.unitTasks.projectHeads
  return (
    <div className="ut-projects" role="group" aria-label={heads.project}>
      <div className="ut-project ut-project-head" aria-hidden="true">
        <span>{heads.project}</span>
        <span>{heads.owner}</span>
        <span>{heads.done}</span>
      </div>
      {projectRows(projects).map((project) => {
        const { epic } = project
        const title = shortTitle(epic.title)
        const { done, total } = progressOf(epic)
        const person = epic.assignee ?? t.unitTasks.row.unassigned
        const team = teamName === undefined ? undefined : t.unitTasks.row.team(teamName(project.teams))
        return (
          <Fragment key={project.key}>
            <PlainButton look="bare" className="ut-project ut-row" aria-current={selected === project.key ? 'true' : undefined} onClick={() => onSelect(project.key)}>
              <span className="ut-cell">
                <StateIcon state={epic.status} />
                <span className="ut-title">{title}</span>
              </span>
              <span className="ut-cell">
                <PriorityIcon priority={epic.effectivePriority} />
                <span className="ut-tag" title={person}>{person}</span>
                {team === undefined ? null : <span className="ut-tag" title={team}>{team}</span>}
              </span>
              <span className="ut-cell ut-progress">
                <Gauge label={t.unitTasks.progressOf(title)} value={done} end={total} startLabel="0" endLabel={t.unitTasks.progress(fmt.integer(done), fmt.integer(total))} />
              </span>
            </PlainButton>
            {childrenOf?.(project.key)}
          </Fragment>
        )
      })}
    </div>
  )
}
