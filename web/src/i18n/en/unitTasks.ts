// The タスク tab of a unit's page (org screen, mock v24): the tasks and the projects of a unit, as a list. Its words follow the owner's mock and docs/glossary.md.
export const unitTasks = {
  what: 'the tasks',
  loading: 'Reading the tasks.',
  switchLabel: 'Tasks or projects',
  tasks: (count: string) => `Tasks ${count}`,
  projects: (count: string) => `Projects ${count}`,
  filters: {
    label: 'Filters',
    priority: 'Priority',
    assignee: 'Assignee',
    project: 'Project',
    all: 'All',
    unassigned: 'No assignee',
    noProject: 'In no project',
    remove: 'Remove the filters',
  },
  states: { backlog: 'Backlog', next: 'Next', inProgress: 'In progress', release: 'Waiting for release', done: 'Done', unknown: 'A state this page does not know' },
  priorities: { highest: 'Highest', high: 'High', medium: 'Medium', low: 'Low', deferred: 'Deferred', none: 'None' },
  priorityOf: (name: string) => `Priority ${name}`,
  group: {
    fold: (state: string, count: string) => `${state}, ${count}`,
    more: (rest: string) => `${rest} more`,
  },
  row: {
    team: (name: string) => `Team ${name}`,
    pullRequest: (number: number) => `PR ${number}`,
    unassigned: 'No assignee',
  },
  list: (state: string) => `Tasks that are ${state.toLowerCase()}`,
  projectHeads: { project: 'Project', owner: 'Priority, lead', done: 'Tasks done' },
  progress: (done: string, total: string) => `${done} of ${total}`,
  progressOf: (title: string) => `Tasks done in ${title}`,
  empty: { title: 'This unit has no tasks', text: 'Tasks appear here once a team’s board has them.' },
  noTeam: { title: 'This unit has no team', text: 'Once the unit has a team, the tasks on its board will appear here.' },
  noMatch: { text: 'No task matches the filters.', remove: 'Remove the filters' },
  teamsMissing: 'These teams’ tasks are not here:',
  missing: (team: string, reason: string) => `${team}: ${reason}`,
  notNamed: 'The node’s answer did not include this team.',
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    unitTasks: typeof unitTasks
  }
}
