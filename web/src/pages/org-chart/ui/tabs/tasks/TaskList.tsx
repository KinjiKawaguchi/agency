import { useState } from 'react'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { PlainButton } from '@/shared/ui/plain-button'
import { PriorityIcon, StateIcon, type Task } from '@/entities/task'
import { groupsOf, pageOf, PAGE, type StateGroup } from './taskModel'
import { BlockedMark } from './BlockedMark'
import '@/i18n/areas/unitTasks'

interface ListProps {
  tasks: readonly Task[]
  /** The name of an org team as the unit shows it, when tasks come from more than one team (the tag is not drawn otherwise). */
  teamName: ((teams: readonly string[]) => string) | undefined
  selected: string | undefined
  onSelect: (key: string) => void
}

/** The tasks by state, in the order the tab lists them; the finished ones start folded, and a group shows `PAGE` rows at a time. */
export function TaskList({ tasks, teamName, selected, onSelect }: ListProps) {
  const groups = groupsOf(tasks)
  return (
    <div className="ut-list">
      {groups.map((group) => (
        <Group key={group.state} group={group} teamName={teamName} selected={selected} onSelect={onSelect} />
      ))}
    </div>
  )
}

function Group({ group, teamName, selected, onSelect }: { group: StateGroup } & Pick<ListProps, 'teamName' | 'selected' | 'onSelect'>) {
  const { t, fmt } = useI18n()
  const [isOpen, setIsOpen] = useState(group.state !== 'done')
  const [asked, setAsked] = useState(PAGE)
  const word = t.unitTasks.states[group.state]
  const { visible, rest, next } = pageOf(group.tasks.length, asked)
  return (
    <section className="ut-group" aria-label={t.unitTasks.list(word)}>
      <PlainButton look="bare" className="ut-group-head" aria-expanded={isOpen} onClick={() => setIsOpen((was) => !was)}>
        <Icon name="open" />
        <StateIcon state={group.state} decorative />
        <span>{t.unitTasks.group.fold(word, fmt.integer(group.tasks.length))}</span>
      </PlainButton>
      {isOpen ? (
        <>
          <ul className="ut-rows">
            {group.tasks.slice(0, visible).map((task) => (
              <TaskRow key={task.key} task={task} teamName={teamName} isSelected={selected === task.key} onSelect={onSelect} />
            ))}
          </ul>
          {rest > 0 ? (
            <PlainButton look="bare" className="ut-more" onClick={() => setAsked((was) => was + PAGE)}>
              {t.unitTasks.group.more(fmt.integer(next))}
            </PlainButton>
          ) : null}
        </>
      ) : null}
    </section>
  )
}

function TaskRow({ task, teamName, isSelected, onSelect }: { task: Task; teamName: ListProps['teamName']; isSelected: boolean; onSelect: (key: string) => void }) {
  const { t } = useI18n()
  const { ticket, project } = task
  const team = teamName === undefined ? undefined : t.unitTasks.row.team(teamName(task.teams))
  const person = ticket.assignee ?? t.unitTasks.row.unassigned
  // A tag is cut before the title is (tasks.css), so each carries its whole text as a title.
  return (
    <li>
      <PlainButton look="bare" className="ut-row" disabled={task.isProvisional === true} aria-current={isSelected ? 'true' : undefined} onClick={() => onSelect(task.key)}>
        <PriorityIcon priority={ticket.effectivePriority} />
        <span className="ut-ref">{ticket.ref}</span>
        <StateIcon state={ticket.status} />
        <span className="ut-title">{ticket.title}</span>
        <BlockedMark ticket={ticket} />
        {project === undefined ? null : <span className="ut-tag" title={project.title}>{project.title}</span>}
        {team === undefined ? null : <span className="ut-tag" title={team}>{team}</span>}
        {ticket.pullRequests.map((pull) => (
          <span key={`${pull.repo}#${pull.number}`} className="ut-tag" title={`${pull.repo}#${pull.number} ${pull.title}`}>
            {t.unitTasks.row.pullRequest(pull.number)}
          </span>
        ))}
        <span className="ut-tag" title={person}>{person}</span>
      </PlainButton>
    </li>
  )
}
