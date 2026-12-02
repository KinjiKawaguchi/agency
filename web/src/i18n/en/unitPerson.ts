// The page of a person or an agent. Its Japanese follows the owner's mock v30 and docs/glossary.md.
export const unitPerson = {
  back: (unit: string) => `‹ ${unit}`,
  notFound: { title: 'No such member', text: 'This member is not in the org.' },
  kinds: { agent: 'Agent', person: 'Person' },
  now: {
    title: 'What they are doing now',
    live: 'Live',
    unreadable: 'The team does not report its state.',
    human: 'A person’s state is shown only when the team’s runtime gives it.',
  },
  recent: { title: 'Recent activity', empty: 'Nothing has happened in the last 6 hours.', noTeam: 'No team under their unit reports activity.' },
  held: {
    title: 'Tasks they hold',
    empty: 'No tasks in progress, waiting for release or next.',
    noProject: 'No project',
    backlog: (count: number, team: string) => ({ link: `${count} in the backlog of ${team}`, rest: '.' }),
    unnamed: 'Their tasks cannot be found, because no team names them.',
    unread: (teams: readonly string[]) => `${teams.join(', ')} cannot be read yet, so what they hold there is not known.`,
  },
  where: { title: 'Where they are', main: 'Main', also: 'Also', head: 'Head' },
} as const
