import { useState } from 'react'
import { useI18n } from '@/i18n'
import { Face } from '@/entities/person'
import { PlainButton } from '@/shared/ui/plain-button'
import { PriorityIcon, shortTitle, StateIcon, type Project, type Task } from '@/entities/task'
import { sourceOf } from './order'
import { BlockedMark } from './BlockedMark'
import { pageOf, PAGE, progressOf } from './taskModel'
import type { Branches, BranchTask, Root } from './treeModel'
import '@/i18n/areas/unitTasks'

interface TreeProps {
  roots: readonly Root[]
  selected: string | undefined
  onOpenTask: (key: string) => void
  onOpenProject: (key: string) => void
}

/** The tasks as a tree: a project faint with its tasks under it, a task in no project beside the projects. The rows at the top and the tasks of each project show `PAGE` at a time. */
export function TaskTree({ roots, selected, onOpenTask, onOpenProject }: TreeProps) {
  const paged = usePaged(roots)
  return (
    <div className="ut-tree">
      <ul className="ut-branches">
        {paged.shown.map((root) => (
          <li key={root.key}>
            {root.kind === 'task' ? (
              <TaskNode task={root.task} isSelected={selected === root.key} onOpen={onOpenTask} />
            ) : (
              <Branch project={root.project} branches={root.branches} selected={selected} onOpenTask={onOpenTask} onOpenProject={onOpenProject} />
            )}
          </li>
        ))}
      </ul>
      <More next={paged.next} onMore={paged.more} />
    </div>
  )
}

type UnderProps = Pick<TreeProps, 'selected' | 'onOpenTask'> & { branches: Branches }

function Branch({ project, onOpenProject, ...under }: { project: Project } & UnderProps & Pick<TreeProps, 'onOpenProject'>) {
  const { t, fmt } = useI18n()
  const { epic } = project
  const { done, total } = progressOf(epic)
  const title = shortTitle(epic.title)
  return (
    <>
      <PlainButton look="bare" className="ut-node ut-parent" aria-current={under.selected === project.key ? 'true' : undefined} onClick={() => onOpenProject(project.key)}>
        <StateIcon state={epic.status} />
        <span className="ut-node-title">{title}</span>
        <BlockedMark ticket={epic} />
        <span className="ut-node-progress" title={t.unitTasks.progressOf(title)}>{t.unitTasks.progress(fmt.integer(done), fmt.integer(total))}</span>
        <PriorityIcon priority={epic.effectivePriority} />
        <Holder name={epic.assignee} />
      </PlainButton>
      <TaskBranches {...under} parent={project.key} />
    </>
  )
}

export function TaskBranches({ parent, ...props }: UnderProps & { parent: string }) {
  const tasks = props.branches.get(parent)
  return tasks === undefined ? null : <Children tasks={tasks} {...props} />
}

function Children({ tasks, ...props }: UnderProps & { tasks: readonly BranchTask[] }) {
  const paged = usePaged(tasks)
  return (
    <>
      <ul className="ut-under">
        {paged.shown.map((task) => (
          <li key={task.key}>
            <TaskNode task={task} isContext={task.isContext} isSelected={props.selected === task.key} onOpen={props.onOpenTask} />
            <TaskBranches {...props} parent={task.key} />
          </li>
        ))}
      </ul>
      <More next={paged.next} onMore={paged.more} />
    </>
  )
}

function TaskNode({ task, isContext, isSelected, onOpen }: { task: Task; isContext?: boolean; isSelected: boolean; onOpen: (key: string) => void }) {
  const { ticket } = task
  return (
    <PlainButton look="bare" className={isContext ? 'ut-node ut-parent' : 'ut-node'} disabled={task.isProvisional === true} aria-current={isSelected ? 'true' : undefined} onClick={() => onOpen(task.key)}>
      <StateIcon state={ticket.status} />
      <span className="ut-node-title">
        {isSelected ? <span className="ut-ref">{ticket.ref}</span> : null}
        {ticket.title}
      </span>
      <PriorityIcon priority={ticket.effectivePriority} isFromParent={sourceOf(ticket) === 'epic'} />
      <BlockedMark ticket={ticket} />
      <Holder name={ticket.assignee} />
    </PlainButton>
  )
}

/** Who holds it, as a face with the name for a screen reader; nothing where nobody does. */
function Holder({ name }: { name: string | undefined }) {
  const { t } = useI18n()
  if (name === undefined) return null
  const label = t.unitTasks.row.heldBy(name)
  return (
    <span className="ut-node-holder" title={label}>
      <Face label={name} kind="agent" size="xs" title={label} />
      <span className="sr-only">{label}</span>
    </span>
  )
}

function usePaged<T>(items: readonly T[]): { shown: readonly T[]; next: number; more: () => void } {
  const [asked, setAsked] = useState(PAGE)
  const { visible, next } = pageOf(items.length, asked)
  return { shown: items.slice(0, visible), next, more: () => setAsked((was) => was + PAGE) }
}

function More({ next, onMore }: { next: number; onMore: () => void }) {
  const { t, fmt } = useI18n()
  if (next === 0) return null
  return (
    <PlainButton look="bare" className="ut-more" onClick={onMore}>
      {t.unitTasks.group.more(fmt.integer(next))}
    </PlainButton>
  )
}
