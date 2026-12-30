import type { ShownEpic } from '@/api/ticketsAnswers'
import type { Project, Task } from './items'

export type BranchTask = Task & { isContext: boolean }
export type Branches = ReadonlyMap<string, readonly BranchTask[]>

/** How far an epic is: its children that are done, out of all of them. */
export const progressOf = (epic: ShownEpic): { done: number; total: number } => ({ done: epic.children.filter((child) => child.status === 'done').length, total: epic.children.length })

/** Keep a matching task's ancestors for context. Only tasks of this project may be parents. */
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

/** The matching tasks and their ancestors, as branches of one project. */
export function branchesOfProject(project: Project, all: readonly Task[], matches: readonly Task[]): Branches {
  const parents = parentsOf(project, all, matches)
  const own = new Set(matches.map(({ key }) => key))
  const branches = new Map<string, BranchTask[]>()
  const ordered = all.toSorted((a, b) => Number(a.ticket.status === 'done') - Number(b.ticket.status === 'done'))
  for (const task of ordered) {
    const key = parents.get(task.key)
    if (key === undefined) continue
    const branch = { ...task, isContext: !own.has(task.key) }
    const siblings = branches.get(key)
    if (siblings === undefined) branches.set(key, [branch])
    else siblings.push(branch)
  }
  return branches
}
