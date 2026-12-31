/** The names of the pages of the organization, in the menu and over each page. Those the other clients' settings say too are in `settingsScreen`. */
export const orgPages = {
  /** The page the entry opens: the tree of the org's units. */
  chart: 'Org chart',
  members: 'Members',
  /** The people who opened a claim link and wait for the owner: there only while someone does. */
  history: 'History',
  approvals: 'Join approvals',
  waiting: (count: number) => `${count} waiting`,
  /** The mark on a page's row where something is wrong. */
  toCheck: 'Needs to be checked',
  /** What opens from the page's name where the menu does not show the pages. */
  pages: 'Pages of the organization',
  /** The search over the list of a page. */
  find: { by: (through: string) => `Search: ${through}`, none: 'Nothing found' },
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    orgPages: typeof orgPages
  }
}
