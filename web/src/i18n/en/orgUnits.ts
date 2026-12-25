// The org screen's unit tree. Its words follow the owner's mock v24 and docs/glossary.md ("Unit": 単位).
export const orgUnits = {
  title: 'Units',
  treeLabel: 'Tree of units',
  count: (units: number, participants: number) => `${units === 1 ? '1 unit' : `${units} units`}, ${participants === 1 ? '1 participant' : `${participants} participants`}`,
  notJoined: 'Not yet joined',
  seatLabel: (name: string) => `${name}, not yet joined`,
  seatsCount: (count: number) => `Not yet joined ${count}`,
  above: 'Units above',
  moreAbove: (hidden: number) => `… ${hidden === 1 ? '1 more level' : `${hidden} more levels`} up`,
  showMore: (shown: number, rest: number) => `Show ${shown} more (${rest} left)`,
  fold: (name: string) => `Fold ${name}`,
  unfold: (name: string) => `Open ${name}`,
  level: (level: number) => `Level ${level}`,
  loading: 'Reading the units.',
  search: {
    field: 'Search units and participants',
    results: 'Search results',
    found: (count: number) => (count === 1 ? '1 result' : `${count} results`),
    more: (rest: number) => `${rest} more. Add a word to narrow them.`,
    none: 'Nothing found. Change the words, or clear them.',
    between: ' › ',
  },
  empty: { title: 'Nothing yet', text: 'Units appear here once the org has them.' },
  chooseOrg: 'Org',
  oldNode: { title: 'The home node looks too old', text: 'It cannot give the org screen. Update the node, and it will show.' },
  what: 'the units',
  page: {
    tabsLabel: (name: string) => `Pages of ${name}`,
    actionsLabel: (name: string) => `Actions of ${name}`,
    back: 'Units',
    head: (name: string) => `Head: ${name}`,
    notFound: { title: 'No such unit', text: 'This unit is not in the org.' },
    choose: 'Choose a unit.',
    tabs: { state: 'State', tasks: 'Tasks', budget: 'Budget', goal: 'Targets', results: 'Results' },
  },
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    orgUnits: typeof orgUnits
  }
}
