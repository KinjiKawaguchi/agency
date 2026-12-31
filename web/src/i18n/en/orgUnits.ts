// The org screen's unit tree. Its words follow the owner's mock v24 and docs/glossary.md ("Unit": チーム).
export const orgUnits = {
  title: 'Units',
  edit: { open: 'Change the organization', short: 'Change', finish: 'Finish editing', done: 'Done', fixed: 'Can’t be changed', later: (name: string) => `The changes of ${name} come first` },
  personHeader: {
    back: (unit: string) => `‹ ${unit}`,
    kinds: { agent: 'Agent', person: 'Person' },
  },
  talkToNamed: (label: string) => `Talk to ${label}`,
  treeLabel: 'Tree of units',
  notJoined: 'Not joined',
  seatLabel: (name: string) => `${name}, not joined`,
  above: 'Units above',
  moreAbove: (hidden: number) => `… ${hidden === 1 ? '1 more level' : `${hidden} more levels`} up`,
  showMore: (shown: number, rest: number) => `Show ${shown} more (${rest} left)`,
  fold: (name: string) => `Fold ${name}`,
  unfold: (name: string) => `Open ${name}`,
  level: (level: number) => `Level ${level}`,
  waiting: (count: string) => `Awaiting an answer: ${count}`,
  loading: 'Reading the units.',
  badges: { head: 'Head', also: 'Also', alsoOf: (unit: string) => `Sits in ${unit}, and is the head here too` },
  /** The mark on a unit in the tree, and on its tab, of which a plugin's rule is not kept. */
  brokenRule: { title: 'A rule of a plugin is not kept', label: 'A rule is not kept' },
  whole: { chart: 'Show the org chart in full screen', page: 'Show this page in full screen', leave: 'Leave full screen' },
  place: { show: (way: string) => `${way}. Show the place in the org`, title: (name: string) => `Where ${name} is in the org` },
  seat: { about: 'No one has joined here yet.', noUnit: 'It is in no unit.', notFound: { title: 'No such seat', text: 'This seat is not in the org. Someone may have joined.' } },
  notLoaded: 'This part could not be loaded.',
  mates: (names: readonly string[]) => names.join(', '),
  only: { button: (name: string) => `Show only ${name}`, way: 'What is shown', whole: 'Show the whole org', all: 'Show every org' },
  search: {
    field: 'Search units and participants',
    none: 'Nothing found',
  },
  empty: { title: 'Nothing yet', text: 'Units appear here once the org has them.' },
  oldNode: { title: 'The home node looks too old', text: 'It cannot give the org screen. Update the node, and it will show.' },
  what: 'the units',
  page: {
    tabsLabel: (name: string) => `Pages of ${name}`,
    actionsLabel: (name: string) => `Actions of ${name}`,
    back: 'Units',
    head: (name: string) => `Head: ${name}`,
    notFound: { title: 'No such unit', text: 'This unit is not in the org.' },
    settings: (name: string) => `Settings of ${name}`,
    tabs: { state: 'State', tasks: 'Tasks', budget: 'Budget', goal: 'Targets', results: 'Results' },
  },
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    orgUnits: typeof orgUnits
  }
}
