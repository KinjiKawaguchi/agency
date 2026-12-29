import type { ChartMember, OrgChart } from '@/api/clientApi'
import type { ShownAgent } from '@/api/conversationAnswers'
import type { PersonKind, PersonState } from '@/api/teamview'
import type { Team } from '@/api/teams'

/** An agent or a person as a screen names them, with what the node has said of who they are. A card finds them by these ids, never by a name or a label. */
export interface Named {
  name: string
  /** None for one that is not a person on the team, such as the board. */
  kind: PersonKind | undefined
  org: string
  /** The team that calls them by the names below; none where a screen of the whole org names a member. */
  team?: string | undefined
  /** What stands on the card for where they are, until or unless the chart says it. */
  teamLabel?: string | undefined
  /** What the screen says they are doing, for a card whose team's view says nothing of them. */
  state?: PersonState | undefined
  /** The org's own id of them, where the screen has it. */
  member?: string | undefined
  /** The name the team's runtime has for them (a view's person `id`). */
  participant?: string | undefined
  /** The target a message to them names: the team's view gives it for each agent that takes messages. */
  talkWith?: string | undefined
}

/** An agent as the node's list of conversations names them. */
export const agentNamed = ({ org, team, teamLabel, label, orgAgent, talkWith, state }: ShownAgent): Named => ({ name: label, kind: 'agent', org, team, teamLabel, member: orgAgent, talkWith, state })

/** A member as the org's chart, or an answer about the org, names them: with the org's own id, and no team. */
export const memberNamed = (org: string, { id, label, kind }: Pick<ChartMember, 'id' | 'label' | 'kind'>, state?: PersonState): Named => ({ name: label, kind: kind === 'agent' ? 'agent' : 'human', org, member: id, state })

/** Who holds a task of a team, by the name the team's runtime has for them: a task says no more of them. */
export const holderNamed = (org: string, team: string, holder: string, teamLabel?: string): Named => ({ name: holder, kind: undefined, org, team, teamLabel, participant: holder })

/** The participant of their team that the ids name; none where the team does not list them. */
export function participantOf({ participant, talkWith, member }: Named, team: Team | undefined): Team['view']['people'][number] | undefined {
  if (team === undefined) return undefined
  const { people } = team.view
  if (participant !== undefined) return people.find((one) => one.id === participant)
  const addressed = talkWith === undefined ? undefined : people.find((one) => one.talkWith === talkWith)
  return addressed ?? (member === undefined ? undefined : people.find((one) => team.agentParties.get(one.id) === member || team.personParties.get(one.id) === member))
}

/**
 * Which member of the org they are: the id the screen has, else the one the home node says the participant is (`agentParties`, `personParties`). A team addresses the viewer by a name of
 * its own, so the participant it calls the viewer is the viewer, unless the node names someone else for it.
 */
export function memberOf(who: Named, team: Team | undefined, viewer: OrgChart['viewer'] | undefined): string | undefined {
  if (who.member !== undefined) return who.member
  const one = participantOf(who, team)
  if (team === undefined || one === undefined) return undefined
  return team.agentParties.get(one.id) ?? team.personParties.get(one.id) ?? (one.id === team.viewer ? viewer : undefined)
}
