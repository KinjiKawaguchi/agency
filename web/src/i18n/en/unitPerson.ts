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
    waiting: {
      none: 'No requests are waiting for your answer.',
      some: (count: number, perTeam: readonly string[]) => `${count} ${count === 1 ? 'request is' : 'requests are'} waiting for your answer (${perTeam.join(', ')}).`,
      team: (team: string, count: number) => `${team} ${count}`,
      inbox: 'See them in the Inbox',
      unread: 'The requests waiting for your answer cannot be read yet.',
    },
  },
  recent: { title: 'Recent activity', empty: 'Nothing has happened in the last 6 hours.', noTeam: 'No team under their unit reports activity.' },
  where: { title: 'Where they are', main: 'Main', also: 'Also', head: 'Head' },
} as const
