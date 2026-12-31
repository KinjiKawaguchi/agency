import { namesOf } from './list'

// The page of a person or an agent. Its Japanese follows the owner's mock v30 and docs/glossary.md.
export const unitPerson = {
  notFound: { title: 'No such participant', text: 'This participant is not in the org.' },
  now: {
    title: 'What they are doing now',
    titleYou: 'What you are doing now',
    live: 'Live',
    unreadable: 'The team does not report its state.',
    // The native apps show this sentence for members without a reported state.
    human: 'A member’s state is shown only when the team’s runtime gives it.',
    teamFailed: 'The team could not be read, so the state is not known.',
    waiting: {
      title: 'Requests for you',
      none: 'No requests are waiting for your answer.',
      some: (count: number, perTeam: readonly string[]) => `${count} ${count === 1 ? 'request is' : 'requests are'} waiting for your answer (${perTeam.join(', ')}).`,
      team: (team: string, count: number) => `${count} in ${team}`,
      inbox: 'See them in the Inbox',
      unread: 'The requests waiting for your answer cannot be read yet.',
      partial: (perTeam: readonly string[]) => `Waiting for your answer: ${perTeam.join(', ')}.`,
      teamsUnread: (teams: readonly string[]) => `${namesOf(teams)} cannot be read yet, so what waits there is not known.`,
    },
  },
  recent: { title: 'Recent activity', empty: 'Nothing has happened in the last 6 hours.', noTeam: 'No team under their unit reports activity.',
    unread: (teams: readonly string[]) => `${teams.join(', ')} could not be read, so what they did lately is not known.`,
  },
  held: {
    title: 'Tasks they hold',
    assignedTitle: 'Assigned tasks',
    empty: 'No tasks in progress, waiting for release or next.',
    noProject: 'No project',
    backlog: (count: number, team: string) => `See ${count} ${count === 1 ? 'task' : 'tasks'} in the backlog of ${team}`,
    unnamed: 'Their tasks cannot be found, because no team names them.',
    unnamedMember: 'Their tasks cannot be found, because no team names them.',
    unread: (teams: readonly string[]) => `${teams.join(', ')} could not be read, so what they hold there is not known.`,
  },
  permissions: {
    title: 'Permissions',
    decides: 'Decides',
    signs: 'Signs',
    reads: 'Reads',
    orgChanges: 'Org changes',
    none: 'None',
    holdsNoKey: 'None (it holds no key)',
    ownTeam: 'Its own team',
    addressedToThem: 'Requests addressed to them',
    rootKeyHere: 'The root key (this node)',
    line: (label: string, value: string) => `${label}: ${value}`,
  },
  where: { title: 'Where they are' },
  head: { alsoOne: (unit: string) => `Also heads ${unit}`, alsoMany: (count: number) => `Also heads ${count} more` },
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    unitPerson: typeof unitPerson
  }
}
