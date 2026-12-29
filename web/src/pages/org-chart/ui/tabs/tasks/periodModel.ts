import type { ShownIteration, ShownMilestone, TeamTickets, Tracker } from '@/api/ticketsAnswers'
import type { Task } from '@/entities/task'
import type { TaskView } from './taskModel'

export type PeriodView = 'milestones' | 'iterations'
export type Period = ShownIteration | ShownMilestone
type PeriodName = PeriodView | 'versions' | 'sprints' | 'cycles'

export interface ViewChoices {
  views: readonly TaskView[]
  tracker: Tracker | undefined
}

/** A list, even an empty one, is an answer. Where sources use different words the tab uses the glossary's. */
export function choicesOf(teams: readonly TeamTickets[]): ViewChoices {
  const available = (['milestones', 'iterations'] as const).filter((key) => teams.some((team) => team[key] !== undefined))
  const trackers = new Set(teams.filter((team) => available.some((key) => team[key] !== undefined)).map(({ tracker }) => tracker))
  return {
    views: ['tree', 'board', 'projects', ...available, 'list'],
    tracker: trackers.size === 1 ? [...trackers][0] : undefined,
  }
}

export function periodName(view: PeriodView, tracker: Tracker | undefined): PeriodName {
  if (tracker === 'jira') return view === 'milestones' ? 'versions' : 'sprints'
  if (tracker === 'linear' && view === 'iterations') return 'cycles'
  return view
}

export interface PeriodGroup {
  period: Period | undefined
  tasks: readonly Task[]
}

/** A board id means the same group across teams. Keep the first team's words, as for a task.
 * A team that did not report the list cannot put a task in the group for none. */
export function periodsOf(teams: readonly TeamTickets[], view: PeriodView, tasks: readonly Task[]): readonly PeriodGroup[] {
  const sources = teams.filter((team) => team[view] !== undefined)
  const periods = new Map<string, Period>()
  const field = view === 'milestones' ? 'milestone' : 'iteration'
  const placement = new Map<string, string | undefined>()
  for (const team of sources) {
    team[view]?.forEach((period) => {
      if (!periods.has(period.id)) periods.set(period.id, period)
    })
    for (const ticket of [...team.epics.flatMap((epic) => epic.children), ...team.withoutEpic]) {
      if (!placement.has(ticket.ref)) placement.set(ticket.ref, ticket[field])
    }
  }
  const visible = tasks.filter((task) => placement.has(task.ticket.ref) && !task.isProvisional)
  return [...periods.values(), undefined].flatMap((period) => {
    const matches = visible.filter((task) => placement.get(task.ticket.ref) === period?.id)
    return matches.length === 0 ? [] : [{ period, tasks: matches }]
  })
}
