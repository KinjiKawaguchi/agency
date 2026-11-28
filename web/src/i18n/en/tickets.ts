// The screen of all the work: every epic with its children and every ticket in no epic, in the order work is handed out.

export const tickets = {
  title: 'Tickets',
  lead: 'Every epic of the org with its children, and every ticket in no epic, as each team’s harness reads its board. They are listed by priority, the order the work is handed out in.',
  org: 'Organization',
  unavailable: 'This node does not report tickets yet.',
  empty: 'No team reports a ticket.',
  epics: 'Epics',
  withoutEpic: 'Tickets in no epic',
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
    // What the team's node said when it refused, in words of this page.
    refusals: {
      harness: 'The team’s harness cannot take priorities yet.',
      owner: 'Only the owner of the team sets a priority.',
      newer: 'A newer decision for this ticket was already applied.',
    },
    // The decision log's row for a priority.
    logged: (ticket: string, priority: string) => `Set the priority of ${ticket} to ${priority}.`,
    loggedClear: (ticket: string) => `Cleared the priority of ${ticket}.`,
  },
} as const
