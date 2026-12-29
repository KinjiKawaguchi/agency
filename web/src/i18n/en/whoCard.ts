// The words of the card on the name of an agent or a person. Its Japanese follows the owner's sample and docs/glossary.md.
export const whoCard = {
  /** The name of the branch of the org they stand on, for a screen reader. */
  place: 'Place in the organization',
  main: 'Main',
  also: 'Also',
  head: 'Head',
  /** What they are at the place they stand in: two of the words above. */
  post: (words: readonly string[]) => words.join(' · '),
  levels: (count: number) => `${count} more levels`,
  mates: (count: number) => `+${count}`,
  waits: (when: string) => `Waiting for your reply · ${when}`,
  moreRequests: (count: number) => `+${count} more`,
  reply: 'Reply',
  tasks: 'Assigned tasks',
  noProject: 'No project',
  unread: (teams: readonly string[]) => `${teams.join(', ')} could not be read, so the tasks there are not known.`,
  failed: 'Could not be read',
  again: 'Read again',
  talk: 'Talk',
  organization: 'See in the org',
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    whoCard: typeof whoCard
  }
}
