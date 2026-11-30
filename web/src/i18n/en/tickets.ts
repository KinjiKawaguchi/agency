// The screen of all the work: every epic with its children and every ticket in no epic, in the order work is handed out.

export const tickets = {
  title: 'Tickets',
  lead: 'Every epic of the org with its children, and every ticket in no epic, as each team’s harness reads its board. They are listed by priority, the order the work is handed out in.',
  org: 'Organization',
  orgNotShown: (asked: string, shown: string) => `The org “${asked}” is not one whose tickets you can read. Showing ${shown}.`,
  unavailable: 'This node does not report tickets yet.',
  empty: 'No team reports a ticket.',
  epics: 'Epics',
  withoutEpic: 'Tickets in no epic',
  finished: (count: number) => `Finished epics (${count})`,
  // `count` is the number as the page's language writes it (with its thousands separators).
  doneTickets: (count: string) => `Done (${count})`,
  openTickets: (count: string) => `Open (${count})`,
  priorities: { highest: 'Highest', high: 'High', medium: 'Medium', low: 'Low', deferred: 'Deferred', unknown: 'A priority this page does not know', none: 'No priority' },
  notHandedOut: 'Not handed out',
  fromEpic: (priority: string) => `${priority}, from its epic`,
  status: { backlog: 'Backlog', next: 'Next', inProgress: 'In progress', release: 'Release', done: 'Done', unknown: 'A status this page does not know' },
  progress: (done: number, total: number) => `${done} of ${total} done`,
  noChildren: 'No children yet.',
  team: (team: string) => `Team ${team}`,
  heldBy: (who: string) => `held by ${who}`,
  unheld: 'held by nobody',
  points: (points: number) => (points === 1 ? '1 point' : `${points} points`),
  pullRequests: 'Open pull requests',
  teamsMissing: 'These teams’ tickets are not here:',
  missing: (team: string, reason: string) => `${team}: ${reason}`,
  source: (path: string) => `The same answer an agent reads: GET ${path}.`,
  // Setting a ticket's priority: the owner's decision, signed by this device and sent like any decision.
  set: {
    label: (title: string) => `Priority of ${title}`,
    placeholder: 'Set the priority…',
    clear: 'Clear it (take the epic’s)',
    notSent: (reason: string) => `Could not send the priority: ${reason}`,
  },
} as const
