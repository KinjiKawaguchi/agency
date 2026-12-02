// The org screen's unit tree. Its words follow the owner's mock v24 and docs/glossary.md ("Unit": 単位).
export const orgUnits = {
  title: 'Units',
  treeLabel: 'Tree of units',
  count: (units: number, members: number) => `${units === 1 ? '1 unit' : `${units} units`}, ${members === 1 ? '1 member' : `${members} members`}`,
  above: 'Units above',
  moreAbove: (hidden: number) => `… ${hidden === 1 ? '1 more level' : `${hidden} more levels`} up`,
  showMore: (shown: number, rest: number) => `Show ${shown} more (${rest} left)`,
  fold: (name: string) => `Fold ${name}`,
  unfold: (name: string) => `Open ${name}`,
  level: (level: number) => `Level ${level}`,
  loading: 'Reading the units.',
  empty: { title: 'Nothing yet', text: 'Units appear here once the org has them.' },
  what: 'the units',
  page: {
    tabsLabel: (name: string) => `Pages of ${name}`,
    back: 'Units',
    head: (name: string) => `Head: ${name}`,
    notFound: { title: 'No such unit', text: 'This unit is not in the org.' },
    choose: 'Choose a unit.',
    tabs: { state: 'State', tasks: 'Tasks', budget: 'Budget', goal: 'Goal', results: 'Results' },
  },
} as const
