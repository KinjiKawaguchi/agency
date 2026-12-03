// The node’s response time.

export const metrics = {
  title: 'Response time of this node',
  lead: 'How long this node took to answer, how long the calls it makes took, and how long its clients waited for their own calls (the network is in that time), by route group. Only the owner reads it, and it stays on this node.',
  bounds: 'A time given for p50, p95, or p99 is the upper bound of the bucket the requests fell in, so it says at most: a duration is not known more exactly.',
  period: 'Period',
  days: (count: number) => (count === 1 ? 'Last day' : `Last ${count} days`),
  unavailable: 'This node does not measure its response time yet.',
  couldNotAnswer: 'The node could not give its measurements.',
  none: 'Nothing was measured in this period yet.',
  atMost: (value: string) => `≤ ${value}`,
  slowerThan: (value: string) => `slower than ${value}`,
  ms: (count: string) => `${count} ms`,
  seconds: (count: string) => `${count} s`,
  budget: {
    title: 'In-node reads against the budget',
    lead: (p95: string) => `An in-node read is one the node answers from its own state. The budget is a p95 of at most ${p95}, in the reference environment.`,
    noReads: 'No in-node read was measured in this period.',
    within: (p95: string) => `Within the budget: p95 ${p95}.`,
    over: (p95: string) => `Over the budget: p95 ${p95}.`,
    undetermined: (p95: string, budget: string) => `Cannot be told against the budget: p95 ${p95}, and the budget of ${budget} lies inside that range.`,
    requests: (count: string) => `${count} reads measured.`,
    overRoutes: 'Reads over the budget',
  },
  groups: {
    title: 'Routes this node answers, by route group',
    callsTitle: 'Calls this node makes',
    clientTitle: (who: string) => `What ${who} waited for`,
    clients: { web: 'the web client', ios: 'the iPhone app', other: 'another client' },
    group: 'Route group',
    requests: 'Requests',
    errors: 'Errors',
    routes: (group: string) => `Routes of ${group}`,
    inNodeRead: 'In-node read',
    names: { desk: 'Inbox', teams: 'Teams', usage: 'Usage', evaluation: 'Evaluation', outcomes: 'Outcomes', devices: 'Devices', push: 'Push notices', federation: 'Federation', metrics: 'Measurements', unmatched: 'Not a route of this node', other: 'Other', runtime: 'Team runtime', peer: 'Other nodes', github: 'GitHub' } as Record<string, string>,
  },
  trend: {
    title: 'Hour by hour',
    lead: 'For each route group, its p95 of each hour. A p95 is the upper bound of its bucket, so it says at most. One scale, in milliseconds (0.5 ms to 30 s), drawn on a log scale; an hour with no call is a gap, not a 0.',
    approximateNote: 'A point is the slowest route’s p95 (this node does not give the buckets of each hour): the group’s own p95 in that hour is at most this.',
    budgetNote: 'A point above the budget line does not say that the budget was broken: the p95 of all the in-node reads together is at most the point.',
    onlyShort: 'The node gives the hours for up to 7 days. Choose a shorter period to see them.',
    inNodeReads: 'In-node reads',
    callGroup: (group: string) => `Calls: ${group}`,
    budget: (value: string) => `Budget ${value}`,
    summary: (title: string, hours: string, latest: string) => `${title}: the p95 of its routes together for each hour, ${hours} hours with calls, the latest ${latest}.`,
    summaryApproximate: (title: string, hours: string, latest: string) => `${title}: the slowest route’s p95 for each hour, ${hours} hours with calls, the latest ${latest}.`,
    show: 'Show the hours',
    caption: (title: string) => `${title}: the hours that had calls, newest first`,
    hour: 'Hour',
    calls: 'Calls',
  },
  objectives: {
    title: 'Objectives',
    lead: 'Response times the operator set for a route group in the node’s configuration. The node says whether each held over this period.',
    target: (group: string, p95: string) => `${group}: p95 ${p95}`,
    measured: (value: string) => `Measured: ${value}.`,
    states: { met: 'Met', notMet: 'Not met', undetermined: 'Cannot be told against this objective', unknown: 'Cannot be told yet' },
  },
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    metrics: typeof metrics
  }
}
