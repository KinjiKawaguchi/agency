// An agent's timeline: its plan as steps, what each took, and what it waits for.
export const timeline = {
  title: 'Timeline',
  /** What could not be loaded, as the failure's sentence names it. */
  what: 'the timeline',
  states: { todo: 'Not started', doing: 'In progress', waiting: 'Waiting', blocked: 'Blocked', unchanged: 'Unchanged', paused: 'Paused', done: 'Done', dropped: 'Dropped' },
  lasted: (minutes: number) => (minutes < 1 ? 'under 1 min' : minutes < 60 ? `${minutes} min` : `${Math.floor(minutes / 60)} h${minutes % 60 === 0 ? '' : ` ${minutes % 60} min`}`),
  waitingFor: (time: string) => `Waiting for ${time}`,
  unchangedFor: (time: string) => `No change for ${time}`,
  pausedFor: (time: string) => `Paused for ${time}`,
  /** A background run of a step, by where it stands. */
  runs: {
    doing: (text: string | undefined, time: string) => (text === undefined ? `Running in the background, ${time}` : `Running in the background: ${text}, ${time}`),
    ended: (text: string | undefined, time: string) => (text === undefined ? `Ran in the background, ${time}` : `Ran in the background: ${text}, ${time}`),
    failed: (text: string | undefined, time: string) => (text === undefined ? `Failed in the background, ${time}` : `Failed in the background: ${text}, ${time}`),
    stopped: (text: string | undefined, time: string) => (text === undefined ? `Stopped in the background, ${time}` : `Stopped in the background: ${text}, ${time}`),
  },
  droppedNote: 'Dropped',
  between: (from: string, to: string) => `${from} to ${to}`,
  since: (from: string) => `from ${from}`,
  fold: (count: number) => `${count} done`,
  /** Where a background run of no step stands. One that is over is not called done: that it went well is not known. */
  runStates: { doing: 'In progress', ended: 'Ended', failed: 'Failed', stopped: 'Stopped' },
  endedRuns: (count: number) => `${count} ended background ${count === 1 ? 'run' : 'runs'}`,
  /** After their number, when some of them failed. */
  failedRuns: (count: number) => ` (${count} failed)`,
  /** A background run whose words the answer does not give. */
  untitledRun: 'Background run',
  /** Beside a title: how many runs of that title stand in the row. */
  often: (count: number) => `${count} times`,
  openRequest: 'Open the request',
  withheld: 'Not shown',
  unreadable: 'Its record cannot be read',
  noPlan: 'No steps',
  progress: (done: number, total: number) => `${done} of ${total} done`,
}

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    timeline: typeof timeline
  }
}
