// The bars of each project's progress on the Tasks tab (#2029), as the words of #2029 were agreed. Progress is a glossary word (docs/glossary.md):
// what the node counts as progress items, never merges.
const plural = (count: number, one: string, many: string): string => `${count} ${count === 1 ? one : many}`

export const projectProgress = {
  what: 'the progress',
  label: 'Progress of each project in the last 24 hours',
  projects: (count: number) => plural(count, 'project', 'projects'),
  windows: {
    lastHour: 'In the last hour',
    between: (from: number, to: number) => `${from}–${to} hours ago`,
  },
  // `picked`, `bar` and `segment` count progress items: only the iPhone app's bars draw them, and its `ProjectProgressWordsTieTests` reads them from here.
  picked: (window: string, items: number, projects: number) => `${window}: ${plural(items, 'progress item', 'progress items')} in ${plural(projects, 'project', 'projects')}`,
  pickedStalled: (projects: number, hours: number) => `${plural(projects, 'project', 'projects')} with no progress for ${hours} hours`,
  clear: 'Clear selection',
  rampFrom: (hours: number) => `${hours} hours ago`,
  rampTo: 'Now',
  lastMove: (duration: string) => `${duration} ago`,
  noMove: (hours: number) => `More than ${hours} hours ago`,
  stalled: (hours: number) => `No progress for ${hours} hours`,
  waiting: (count: number) => `Pull requests waiting: ${count}`,
  tasksCaption: (done: number, total: number) => `${done} of ${total} done`,
  // `tasksDone` and `tasksOf` are the Android bar's: its words check (`android/tools/org-words.mjs`) reads them from here.
  tasksDone: (done: number, total: number, inDay: number) => `${done} of ${total} done (${inDay} in the last 24 hours)`,
  tasksOf: (title: string, done: number, total: number, inDay: number) => `${title}: ${done} of ${total} tasks done, ${inDay} of them in the last 24 hours`,
  doneOf: (title: string, done: number, total: number) => `${title}: ${done} of ${total} tasks done`,
  doneSegment: (window: string, tasks: number) => `${window}: ${plural(tasks, 'task', 'tasks')} done`,
  doneBefore: (tasks: number) => `Before the last 24 hours: ${plural(tasks, 'task', 'tasks')} done`,
  pickedDone: (window: string, tasks: number, projects: number) => `${window}: ${plural(tasks, 'task', 'tasks')} done in ${plural(projects, 'project', 'projects')}`,
  bar: (title: string, total: number) => `${title}: ${plural(total, 'progress item', 'progress items')}`,
  segment: (window: string, items: number) => `${window}: ${plural(items, 'progress item', 'progress items')}`,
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
