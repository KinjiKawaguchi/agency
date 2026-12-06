// The participants and work screen.

export const people = {
  title: 'Participants and work',
  team: (label: string) => `${label} team`,
  summary: (working: number, total: number) => `${working} of ${total} participants are working.`,
  waitingOnYou: (count: number) => (count === 1 ? '1 is waiting for your answer.' : `${count} are waiting for your answer.`),
  roles: { lead: 'Lead' },
  stateTags: { 'needs-you': 'Your turn', working: 'Working', waiting: 'Waiting', idle: 'Idle', away: 'Away' },
  since: (when: string) => `Since ${when}`,
  holding: 'Holding',
  moreHeld: (count: number) => `+${count} more`,
  moreWork: (count: number) => `Show ${count} more`,
  openDecisions: 'Open decisions',
  waitingForAnswer: 'Waiting for your answer',
  workTitle: 'Work in progress',
  noWork: 'Nothing is in progress.',
  blockedTitle: 'Blocked work',
  unassigned: 'Unassigned',
  blockedReasons: {
    needsDecision: 'Needs a decision',
    external: 'Waiting on an outside party',
    waitingOnPrevious: 'Waiting on earlier work',
    timeOrEquipment: 'Waiting on time or equipment',
  },
  blockedSince: (when: string) => `since ${when}`,
  eta: {
    none: 'No forecast yet',
    around: (when: string) => `Expected around ${when}`,
    latest: (when: string) => `by ${when} at the latest`,
    overBudget: (basis: string) => `Past its forecast (${basis})`,
  },
  epicsTitle: 'Project forecasts',
  noEpics: 'No projects yet.',
  epicBar: (total: number, done: number, doing: number, blocked: number) => `${done} of ${total} done, ${doing} in progress, ${blocked} blocked`,
  legend: { done: 'Done', doing: 'In progress', blocked: 'Blocked', rest: 'Not started' },
  epicDone: 'Done',
  epicDoneOn: (when: string) => `Done ${when}`,
  epicFinish: (when: string) => `Expected to finish around ${when}`,
  epicBlockedBy: (list: string) => `Blocked: ${list}`,
  noTeams: 'You have no teams yet.',
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    people: typeof people
  }
}
