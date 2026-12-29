// The one line about the teams that could not be read, on every screen that shows what they hold.

export const unreadTeams = {
  requests: {
    one: (name: string) => `The requests of ${name} could not be read`,
    many: (count: number) => `The requests of ${count} teams could not be read`,
  },
  work: {
    one: (name: string) => `${name} could not be read`,
    many: (count: number) => `${count} teams could not be read`,
  },
  /** What the mark beside the line is called: behind it stand the teams, their reasons and the times. */
  about: 'About what could not be read',
  /** Said of a team whose own node gave its reason as a sentence, with no code. */
  nodeSaid: (reason: string) => `Its node could not be reached: ${reason}`,
  since: (when: string) => `What was read at ${when} is shown.`,
  never: 'It has not been read yet.',
  workMissing: 'The blocked work of a team that could not be read is not here.',
  readAgain: 'Read again',
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    unreadTeams: typeof unreadTeams
  }
}
