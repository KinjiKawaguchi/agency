export const teamSettings = {
  agent: {
    products: { 'claude-code': 'Claude Code', codex: 'Codex' },
    levels: { low: 'Low', medium: 'Medium', high: 'High' },
    title: 'Settings', job: 'Job', edit: 'Change job', product: 'Product', model: 'Model', effort: 'Reasoning effort', brief: 'Instructions',
    about: 'After approval, changes take effect the next time the agent starts.',
  },
  /** Of the organization itself, whose name and head no screen changes. */
  org: { name: 'It can’t be changed for now.', head: 'Change it on the home node with the command agency org-head.' },
  title: (name: string) => `${name} settings`,
  back: 'Back to the chart', close: 'Close settings',
  basics: 'Basics', team: 'Team', agents: 'Agents', name: 'Name',
  lead: 'Lead', parent: 'Team above', parentAbout: 'The team this team belongs to.',
  node: 'Node', requests: 'Requests go to', senders: 'Who can write',
  requestsAbout: 'Requests from agents without an addressee go to this member.',
  talkAbout: 'Choose whether browsers can send messages to the agents of this team. With apps only, messages sent from browsers will not reach them.',
  appRequired: 'Changes require approval in the app.',
  apps: 'Apps only', both: 'Apps and browsers', local: 'Set by the team’s node', unset: 'Not set',
  delegates: 'Who can change the organization',
  delegatesAbout: 'These members and agents can change the organization within this team. “Permissions” on the page of each shows what needs approval.',
  end: (name: string) => `End the delegation to ${name}`,
  delegated: (units: number, agents: number) => `Up to ${units} teams and ${agents} agents`,
  limits: (budget: string, until?: string) => `Up to ${budget} a week${until ? ` · until ${until}` : ''}`,
  none: 'Nobody', below: 'Subteams', noTeams: 'No subteams', addTeam: 'Add a team',
  teamName: 'Team name', duplicate: 'There is a team with this name.',
  add: 'Add', remove: 'Delete team', cannotDelete: 'Why this team can’t be deleted',
  notEmpty: 'Move members, agents, unclaimed seats and subteams first. The team must have no participant names or delegations left.',
  undoDelete: 'Undo deletion', undoAdd: (name: string) => `Undo adding ${name}`,
  agentsAbout: 'An agent starts working when it is started on the node that runs this team.',
  addAgent: 'Add an agent', noAgents: 'No agents', newAgent: (name: string) => `Add “${name}” as a new agent`,
  takeOut: (name: string) => `Take ${name} out of the team`, putBack: (name: string) => `Put ${name} back`,
  search: 'Search by name', searchOrName: 'Search by name or enter a new name',
  noMatches: 'No matches', invalid: 'Use one line with 1 to 80 printable characters.',
  changed: 'Changed', undo: 'Undo', changes: (count: number) => count === 1 ? '1 change' : `${count} changes`,
  hardware: 'May need a device that keeps its key in hardware.',
  conflict: 'Another change depends on this one. Undo that change first.',
  failed: 'This change is not possible in the current draft.',
  leave: 'Discard the changes?', discard: 'Discard changes', cancel: 'Keep editing',
  leaving: 'Closing settings will discard the changes made here. Earlier changes to the chart will stay.',
}

declare module '../words' {
  interface EnglishWords {
    teamSettings: typeof teamSettings
  }
}
