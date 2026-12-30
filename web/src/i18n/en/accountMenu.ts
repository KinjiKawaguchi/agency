/** The menu that opens from the person's own name: how much of each subscription is used, and the way out. */
export const accountMenu = {
  limits: 'Plan limits',
  readRefused: 'Could not read the plan limits.',
  windows: { sevenDay: '1 week', fiveHour: '5 hours' },
  used: (window: string, percent: string) => `${window}: ${percent} used`,
  runsOut: (when: string) => `Runs out around ${when}`,
  resets: (when: string) => `Resets ${when}`,
  stale: (window: string) => `${window}: no usage has been read since the reset.`,
  unread: 'The usage of this plan could not be read.',
  more: (count: string) => `${count} more`,
  fold: 'Fold',
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    accountMenu: typeof accountMenu
  }
}
