import { namesOf } from './list'

// What is happening in the teams of a unit: the events of a member's page, and the progress of the org. The rest is what the apps' 状態 tab says, which reads its words here. Its Japanese follows the owner's mock v24 and docs/glossary.md.
export const unitState = {
  title: 'Happening now',
  live: 'Live',
  agents: {
    title: 'Agents',
    none: 'No agent gives a state.',
    unreadable: 'Its state cannot be read',
    since: (time: string) => `since ${time}`,
  },
  flow: {
    title: 'What happened',
    empty: 'Nothing has happened in this unit yet.',
    unread: (teams: readonly string[]) => `What happened in ${namesOf(teams)} cannot be read yet.`,
    from: (from: string, to: string) => `${from} → ${to}`,
    messageTo: 'a message',
    added: (ref: string) => `${ref} was added`,
    addedFor: (ref: string, who: string) => `${ref} was added (for ${who})`,
    changed: (ref: string, from: string, to: string) => `${ref}: ${from} → ${to}`,
    opened: (ref: string) => `${ref}: a pull request was opened`,
    merged: (ref: string) => `${ref}: a pull request was merged`,
  },
  progress: {
    title: 'Progress',
    period: 'Period',
    days: (count: number) => `${count} days`,
    figures: {
      merged: 'Merged',
      reverts: 'Reverts',
      members: 'Members who worked',
      busy: 'Busy',
      cost: 'Cost',
      costNotKnown: 'Not known: no team reports token usage',
      costLeftOut: (unknown: number, total: number) => `${unknown} of ${total} teams ${unknown === 1 ? 'reports' : 'report'} no token usage; the figure leaves ${unknown === 1 ? 'it' : 'them'} out`,
    },
    teamCostNotKnown: 'not known',
    perDay: 'Merged per day',
    day: (date: string, count: number) => `${date}: ${count} merged`,
    teams: 'Teams',
    teamMerged: 'Merged',
    waited: (time: string) => `At least ${time}`,
    waitedWhy: 'Time spent waiting for a reply (it may have been longer)',
    teamFailed: (team: string) => `The numbers of ${team} could not be read.`,
    // When the node gave a code for the team, its sentence (`app.reasonCodes`) follows, and the node's own text is not drawn.
    teamFailedFor: (team: string, cause: string) => `The numbers of ${team} could not be read. ${cause}`,
    failed: 'The numbers could not be read.',
  },
  status: { backlog: 'Backlog', next: 'Next', inProgress: 'In progress', release: 'Waiting for release', done: 'Done' },
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    unitState: typeof unitState
  }
}
