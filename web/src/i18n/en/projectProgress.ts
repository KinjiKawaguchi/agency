// The bars of each project's progress on the Tasks tab (#2029), as the words of #2029 were agreed. Progress is a glossary word (docs/glossary.md):
// what the node counts as progress items, never merges.
const plural = (count: number, one: string, many: string): string => `${count} ${count === 1 ? one : many}`

export const projectProgress = {
  what: 'the progress',
  label: 'Progress of each project in the last 24 hours',
  historyOf: (project: string) => `${project}: progress over time`,
  projects: (count: number) => plural(count, 'project', 'projects'),
  windows: {
    lastHour: 'In the last hour',
    between: (from: number, to: number) => `${from}–${to} hours ago`,
  },
  pickedStalled: (projects: number, hours: number) => `${plural(projects, 'project', 'projects')} with no progress for ${hours} hours`,
  clear: 'Clear selection',
  rampFrom: (hours: number) => `${hours} hours ago`,
  rampTo: 'Now',
  lastMove: (duration: string) => `${duration} ago`,
  noMove: (hours: number) => `More than ${hours} hours ago`,
  stalled: (hours: number) => `No progress for ${hours} hours`,
  waiting: (count: number) => `Pull requests waiting: ${count}`,
  tasksCaption: (done: number, total: number) => `${done} of ${total} done`,
  tasksOf: (title: string, done: number, total: number, inDay: number) => `${title}: ${done} of ${total} tasks done, ${inDay} of them in the last 24 hours`,
  doneOf: (title: string, done: number, total: number) => `${title}: ${done} of ${total} tasks done`,
  doneSegment: (window: string, tasks: number) => `${window}: ${plural(tasks, 'task', 'tasks')} done`,
  doneBefore: (tasks: number) => `Before the last 24 hours: ${plural(tasks, 'task', 'tasks')} done`,
  pickedDone: (window: string, tasks: number, projects: number) => `${window}: ${plural(tasks, 'task', 'tasks')} done in ${plural(projects, 'project', 'projects')}`,
  failed: 'The progress could not be read.',
  reload: 'Read the progress again',
  teamUnread: 'Its team’s progress could not be read.',
  cut: 'A team had more progress than the node returns in one read, so the oldest hours show less than happened.',
  open: (title: string) => `Open ${title}`,
}

declare module '../words' {
  interface EnglishWords {
    projectProgress: typeof projectProgress
  }
}
