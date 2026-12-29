// The org screen's unit tree. Its words follow the owner's mock v24 and docs/glossary.md ("Unit": 単位).
export const orgUnits = {
  title: 'Units',
  treeLabel: 'Tree of units',
  count: (units: number, participants: number) => `${units === 1 ? '1 unit' : `${units} units`}, ${participants === 1 ? '1 participant' : `${participants} participants`}`,
  notJoined: 'Not joined',
  seatLabel: (name: string) => `${name}, not joined`,
  seatsCount: (count: number) => `Not joined ${count}`,
  above: 'Units above',
  moreAbove: (hidden: number) => `… ${hidden === 1 ? '1 more level' : `${hidden} more levels`} up`,
  showMore: (shown: number, rest: number) => `Show ${shown} more (${rest} left)`,
  fold: (name: string) => `Fold ${name}`,
  unfold: (name: string) => `Open ${name}`,
  level: (level: number) => `Level ${level}`,
  loading: 'Reading the units.',
  badges: { head: 'Head', also: 'Also', alsoOf: (unit: string) => `Sits in ${unit}, and is the head here too` },
  whole: { chart: 'Show the org chart in full screen', page: 'Show this page in full screen', leave: 'Leave full screen' },
  place: { show: (way: string) => `${way}. Show the place in the org`, title: (name: string) => `Where ${name} is in the org` },
  seat: { about: 'No one has joined here yet.', noUnit: 'It is in no unit.', notFound: { title: 'No such seat', text: 'This seat is not in the org. Someone may have joined.' } },
  notLoaded: 'This part could not be loaded.',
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
    settings: (name: string) => `Settings of ${name}`,
    blockedMissing: 'These teams could not be read, so their blocked work is not here:',
    /** Ends that sentence after the names of the teams; why they could not be read follows it. */
    blockedMissingEnd: '. ',
    tabs: { state: 'State', tasks: 'Tasks', budget: 'Budget', goal: 'Targets', results: 'Results' },
  },
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    orgUnits: typeof orgUnits
  }
}
