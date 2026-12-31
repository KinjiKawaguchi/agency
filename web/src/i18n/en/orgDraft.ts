export const orgDraft = {
  job: (agent: string, from?: string, to?: string) => `Change the job of ${agent} from ${from ?? 'the node’s choice'} to ${to ?? 'the node’s choice'}.`,
  renameTeam: (team: string, label: string) => `Rename the team ${team} to ${label}.`,
  node: (team: string, from: string, to: string) => `Run ${team} on ${to} in place of ${from}.`,
  apps: (team: string) => `Stop browsers from sending messages to the agents of ${team}.`,
  end: (team: string, who: string) => `End the delegation to ${who} for ${team}.`,
  deleteTeam: (team: string) => `Delete the empty team ${team}.`,
  join: (team: string, name: string, id: string) => `Add ${id} to ${team} under the participant name ${name}.`,
  leave: (team: string, name: string, id: string) => `Remove the participant name ${name} for ${id} from ${team}.`,
  team: (team: string, parent: string) => `Add the team ${team} under ${parent}.`,
  agent: (agent: string, unit: string, job?: string) => `Add the agent ${agent} to ${unit}.${job ? ` Its job is ${job}.` : ''}`,
  seat: (seat: string, unit: string) => `Add the unclaimed seat ${seat} to ${unit}.`,
  rename: (seat: string, name: string) => `Rename the unclaimed seat ${seat} to ${name}.`,
  head: (unit: string, who: string, previous?: string) => `Make ${who} the head of ${unit}${previous ? ` in place of ${previous}` : ''}.`,
  move: (what: string, to: string, from?: string) => `Move ${what}${from ? ` from ${from}` : ''} to ${to}.`,
  out: (agent: string, unit: string) => `Take ${agent} out of ${unit} and keep it in the organization without a team.`,
}

declare module '../words' {
  interface EnglishWords {
    orgDraft: typeof orgDraft
  }
}
