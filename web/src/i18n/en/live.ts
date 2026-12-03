// The live page: what the agents are doing now.

export const live = {
  title: 'Live',
  experimental: 'Experimental',
  lead: 'A page to leave open: what is being added, who writes to whom, what each agent is on, and what lands. Rough on purpose.',
  notReported: 'This node does not report activity yet. Who works on what follows the teams as always; the feed and the messages start when it does.',
  delayed: (teams: string) => `The feed of ${teams} is late.`,
  noAgents: 'No agents to draw yet.',
  status: { backlog: 'Backlog', next: 'Next', inProgress: 'In progress', release: 'Release', done: 'Done' },
  graph: {
    title: 'Who writes to whom',
    hint: 'A line lights up when a message passes; busier links are thicker.',
    label: 'Messages between agents: agents as points, joined by lines',
    agent: (name: string, team: string) => `${name}, ${team} team`,
    others: 'Others (not in a team here)',
    othersMore: (shown: number, total: number) => `Others (not in a team here): ${shown} of ${total} shown`,
  },
  feed: {
    title: 'What is happening',
    empty: 'Nothing in the last hour yet.',
    notRead: 'The feed could not be read yet.',
    added: (ref: string, title: string) => `New: ${ref} ${title}`,
    changed: (ref: string, title: string, from: string, to: string) => `${ref} ${title}: ${from} → ${to}`,
    opened: (ref: string, title: string) => `Pull request opened: ${ref} ${title}`,
    merged: (ref: string, title: string) => `Pull request merged: ${ref} ${title}`,
    leadTime: (duration: string) => `in ${duration}`,
    message: (from: string, to: string) => `${from} → ${to}`,
  },
  board: {
    title: 'Working on now',
    idle: 'Nothing assigned',
    more: (count: number) => `+${count} more`,
    epic: (ref: string, title: string) => `in ${title} (${ref})`,
  },
  throughput: {
    title: 'Throughput',
    lastHour: 'Merged in the last hour',
    today: 'Merged today',
    lead: 'Lead time, pull request (median)',
    none: '—',
    bins: 'Merges in each 5 minutes of the last hour',
    landed: (ref: string) => `Landed: ${ref}`,
  },
} as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    live: typeof live
  }
}
