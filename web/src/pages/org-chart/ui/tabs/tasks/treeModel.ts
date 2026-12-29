// The tree of a unit's tasks: each project with its tasks under it, and the tasks in no project beside them. The node gives the order; the tree only puts what is finished
// after what is not, among the tasks under one project and among the rows at the top.
import type { ShownStatus } from '@/api/ticketsAnswers'
import { isFinished, tasksOfProject } from './taskModel'
import type { Project, Task } from '@/entities/task'

export type Root =
  | { kind: 'project'; key: string; project: Project; branches: Branches }
  | { kind: 'task'; key: string; task: Task }

/** The states the tree can be narrowed to, in the order of its choices; a state this page does not know is under "all" only. */
export const STATE_CHOICES: readonly ShownStatus[] = ['backlog', 'next', 'inProgress', 'release', 'done']

export type StateChoice = 'all' | ShownStatus

/** The choices to offer: the states some task is in, and the chosen one, so that it can still be seen and left when its last task has moved on. */
export const statesOf = (tasks: readonly Task[], chosen: StateChoice): readonly ShownStatus[] =>
  STATE_CHOICES.filter((state) => state === chosen || tasks.some(({ ticket }) => ticket.status === state))

export const tasksInState = (tasks: readonly Task[], chosen: StateChoice): readonly Task[] => (chosen === 'all' ? tasks : tasks.filter(({ ticket }) => ticket.status === chosen))

/** The same items in the same order, with those that are done behind those that are not. */
const doneLast = <T>(items: readonly T[], isDone: (item: T) => boolean): readonly T[] => [...items.filter((item) => !isDone(item)), ...items.filter(isDone)]

const isTaskDone = ({ ticket }: Task): boolean => ticket.status === 'done'

export type BranchTask = Task & { isContext: boolean }
export type Branches = ReadonlyMap<string, readonly BranchTask[]>

/** Keep a matching task's ancestors for context. Only tasks of this project may be parents.
 * Stop at an ancestor already placed, or break a loop at its last link. */
function parentsOf(project: Project, all: readonly Task[], matches: readonly Task[]): ReadonlyMap<string, string> {
  const byRef = new Map(all.filter((task) => !task.isProvisional).map((task) => [task.ticket.ref, task]))
  const parents = new Map<string, string>()
  for (const task of matches) {
    const path = new Set<string>()
    let next: Task | undefined = task
    while (next !== undefined && !parents.has(next.key)) {
      path.add(next.key)
      const parent: Task | undefined = next.ticket.parent === undefined ? undefined : byRef.get(next.ticket.parent)
      const above: Task | undefined = parent !== undefined && !path.has(parent.key) ? parent : undefined
      parents.set(next.key, above?.key ?? project.key)
      next = above
    }
  }
  return parents
}

function branchesOf(project: Project, all: readonly Task[], matches: readonly Task[]): Branches {
  const parents = parentsOf(project, all, matches)
  const own = new Set(matches.map(({ key }) => key))
  const branches = new Map<string, Set<BranchTask>>()
  for (const task of doneLast(all, isTaskDone)) {
    const key = parents.get(task.key)
    if (key === undefined) continue
    const siblings = branches.get(key) ?? new Set<BranchTask>()
    siblings.add({ ...task, isContext: !own.has(task.key) })
    branches.set(key, siblings)
  }
  return new Map(Array.from(branches, ([key, siblings]) => [key, [...siblings]]))
}

/** Projects with matches, then matching tasks in no project. Keep the node's order among siblings with finished tasks last. */
export function rootsOf(projects: readonly Project[], tasks: readonly Task[], all: readonly Task[]): readonly Root[] {
  const parents = projects.flatMap((project): Root[] => {
    const under = tasksOfProject(tasks, project.key)
    return under.length === 0 ? [] : [{ kind: 'project', key: project.key, project, branches: branchesOf(project, tasksOfProject(all, project.key), under) }]
  })
  const alone = tasks.filter((task) => task.project === undefined).map((task): Root => ({ kind: 'task', key: task.key, task }))
  return doneLast([...parents, ...alone], (root) => (root.kind === 'task' ? isTaskDone(root.task) : isFinished(root.project)))
}
