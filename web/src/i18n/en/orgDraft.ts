export const orgDraft = {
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
