// The page of the latency, for developers. The names of the route groups and what the node answers in place of numbers are in metrics, which the apps read too.

export const latency = {
  period: 'Period',
  periods: { '1': '1 day', '7': '7 days', '30': '30 days' },
  kinds: {
    reads: 'Answers of the home node',
    answers: 'Its other answers',
    web: 'What the browser waited for',
    ios: 'What the iPhone app waited for',
    otherClient: 'What another app waited for',
    calls: 'Calls the home node makes',
  },
  /** What a kind's ⓘ says. */
  about: {
    reads: 'The reads the home node answers from its own state, without asking a team or another node.',
    answers: 'Writes, and answers that wait for a team or for another node. They have no limit.',
    clients: 'The time from the call to its answer, the network included.',
    calls: 'What the home node asked of teams, of other nodes and of the services that deliver notifications.',
  },
  aboutKind: (kind: string) => `About “${kind}”`,
  ms: (count: string) => `${count} ms`,
  /** A time past the last step, which is given in seconds. */
  slowerThan: (seconds: string) => `over ${seconds} s`,
  limit: (time: string) => `Limit ${time}`,
  isOver: 'Over the limit',
  isUnclear: 'It cannot be told whether it is over the limit',
  callsOver: (count: number) => `${count} of its calls over the limit`,
  callsUnclear: (count: number) => `For ${count} of its calls, it cannot be told whether the limit was kept`,
  overCount: (count: number) => `${count} over the limit`,
  unclearCount: (count: number) => `For ${count}, it cannot be told whether the limit was kept`,
  allWithin: 'All within the limits',
  nothingYet: 'Nothing was measured in this period yet.',
  readRefused: 'Could not read the latency measurements.',
  notMeasured: 'This home node does not measure its latency.',
  median: 'Median',
  count: 'Calls',
  errors: 'Errors',
  howToRead: 'How to read the numbers',
  reading: '“95%” means that 95 of every 100 calls were done within this time. A time is the upper edge of the step it falls in, so it may have been a little shorter.',
  routes: (group: string) => `95% of each call of ${group}`,
  hours: '95% of each hour',
  hoursOf: (group: string) => `95% of each hour of ${group}`,
  aboutHours: 'About the 95% of each hour',
  slowestHours: 'A point is the 95% of the slowest call of that hour. The whole group was at most that, so a point above the limit does not say that the group was.',
  onlyShort: 'The hours are there for up to 7 days.',
  noCalls: 'No calls',
  /** The hour that starts at a time, which is given with its hour alone. */
  hourFrom: (time: string) => time,
  calls: (count: string) => `${count} calls`,
  /** One hour, as it is read aloud. */
  hour: (parts: readonly string[]) => parts.join(', '),
  goals: 'Goals of the operator',
  aboutGoals: 'Times the operator set for the answers of a route group in the node’s settings. The node says whether each was kept.',
  goal: (time: string) => `at most ${time}`,
  measured: (time: string) => `measured ${time}`,
  goalStates: { met: 'Met', notMet: 'Not met', undetermined: 'Cannot be told', unknown: 'Not known yet' },
}

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    latency: typeof latency
  }
}
