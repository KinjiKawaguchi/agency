import type { ShownAgent } from '../api/conversationAnswers'
import { useTalkAccess } from './useTalkAccess'

const NONE: readonly ShownAgent[] = []

/**
 * The agents the node lists for this viewer to talk to, for the screens that offer "Talk to" where an agent is drawn. Until the node has answered, and for
 * anyone it does not answer (a guest, a node without `agentMessages`, a refusal, a failed read), there are none: a screen then draws no button, never a
 * disabled one. The read is the Talk page's own, so a card asks nothing the page would not.
 */
export function useTalkableAgents(): readonly ShownAgent[] {
  const access = useTalkAccess()
  return access.status === 'available' ? access.list.agents : NONE
}

/** The entry of the org's agent `member` (an id of `agents[]` in units), when the node lists one. */
export const orgAgentEntry = (agents: readonly ShownAgent[], org: string, member: string): ShownAgent | undefined =>
  agents.find((agent) => agent.org === org && agent.orgAgent === member)

/** The entry of a team's participant by the `talkWith` its team's view gives it, when the node lists one. */
export const participantEntry = (agents: readonly ShownAgent[], org: string, team: string, talkWith: string): ShownAgent | undefined =>
  agents.find((agent) => agent.org === org && agent.team === team && agent.talkWith === talkWith)
