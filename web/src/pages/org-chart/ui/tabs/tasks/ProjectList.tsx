import { Fragment, type ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { PlainButton } from '@/shared/ui/plain-button'
import { ProgressRing } from '@/shared/ui/progress-ring'
import { PriorityIcon, shortTitle, type Project } from '@/entities/task'
import { ViewIcon } from './TaskViewWord'
import { progressOf, projectRows } from './taskModel'
import '@/i18n/areas/unitTasks'

interface History {
  open: string | undefined
  label: (project: string) => string
  toggle: (key: string) => void
  content: ReactNode
}

interface Props {
  projects: readonly Project[]
  teamName: ((teams: readonly string[]) => string) | undefined
  selected: string | undefined
  onSelect: (key: string) => void
  childrenOf?: ((key: string) => ReactNode) | undefined
  history?: History
}

/** Each project's heading keeps its completion beside the name and its task branches underneath. */
export function ProjectList({ projects, teamName, selected, onSelect, childrenOf, history }: Props) {
  const { t, fmt } = useI18n()
  return (
    <div className="ut-projects" role="group" aria-label={t.unitTasks.projectHeads.project}>
      {projectRows(projects).map((project) => {
        const { epic } = project
        const title = shortTitle(epic.title)
        const { done, total } = progressOf(epic)
        const person = epic.assignee ?? t.unitTasks.row.unassigned
        const team = teamName === undefined ? undefined : t.unitTasks.row.team(teamName(project.teams))
        const expanded = history !== undefined && history.open === project.key
        const completion = t.unitTasks.progress(fmt.integer(done), fmt.integer(total))
        const ring = <ProgressRing done={done} total={total} label={completion} />
        return (
          <Fragment key={project.key}>
            <div className="ut-project-heading">
              <PlainButton look="bare" className="ut-project ut-row" aria-current={selected === project.key ? 'true' : undefined} onClick={() => onSelect(project.key)}>
                <ViewIcon view="projects" />
                <span className="ut-title">{title}</span>
                <PriorityIcon priority={epic.effectivePriority} />
                <span className="ut-tag" title={person}>{person}</span>
                {team === undefined ? null : <span className="ut-tag" title={team}>{team}</span>}
              </PlainButton>
              {history === undefined ? ring : (
                <PlainButton look="bare" className="ut-project-ring" aria-label={history.label(title)} aria-description={completion} aria-expanded={expanded} onClick={() => history.toggle(project.key)}>
                  {ring}
                </PlainButton>
              )}
            </div>
            {expanded ? history.content : null}
            {childrenOf?.(project.key)}
          </Fragment>
        )
      })}
    </div>
  )
}
