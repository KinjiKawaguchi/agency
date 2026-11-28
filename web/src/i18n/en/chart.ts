// The chart of an org's people and AI agents.

export const chart = {
  empty: 'Nobody is on this chart yet.',
  holds: (people: number, agents: number) => `${people} ${people === 1 ? 'person' : 'people'}, ${agents} ${agents === 1 ? 'agent' : 'agents'}`,
  waiting: (count: number) => (count === 1 ? '1 request waiting' : `${count} requests waiting`),
  head: (role: string, name: string) => `${role}: ${name}`,
  noHead: 'No head',
  roles: { organization: 'Head of the organization', department: 'Department head', team: 'Team lead' },
  reportsTo: (name: string) => `Reports to ${name}`,
  alsoHeads: (count: number) => `Heads ${count} units`,
  sitsIn: (unit: string) => `Sits in ${unit}`,
  fold: (unit: string) => `Fold ${unit}`,
  unfold: (unit: string) => `Unfold ${unit}`,
  foldAll: 'Fold all',
  unfoldAll: 'Unfold all',
  folding: 'Folding',
  openOrg: (org: string) => `Open the chart of ${org}`,
  runtimeLead: (name: string) => `The team’s runtime says its lead is ${name}`,
  agent: 'Agent',
  person: 'Person',
} as const
