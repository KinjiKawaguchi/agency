import { useTeams } from '@/entities/team/@x/presence'
import { teamKey, type Team } from '@/api/teams'
import type { AgentReading } from './useAgentStates'

/** What the teams of an org say each of its people is doing: the org person's id to the state of the participant the home node says it is, with the name each team's runtime gives them. */
export interface PersonStates {
  readings: ReadonlyMap<string, AgentReading>
  /** The teams are still being read: a person with no state yet is not one that has none. */
  isLoading: boolean
}

/** The state of each person of `org` that a team view tells, by the node's join of a participant to an org person (`personParties`), and the viewer's own by the team's name for them. */
export function usePersonStates(org: string, viewer: string | undefined): PersonStates {
  const { teams, isLoading } = useTeams()
  return { readings: readPersons(teams, org, viewer), isLoading }
}

/**
 * What the given teams (read ones) say of each person of `org`. A participant the node does not name as a person says nothing, and a team another org owns says
 * nothing: a name or a label is never matched, so a participant called `bob` is not the person `bob`. The one exception is the viewer, whom a team addresses by a
 * name of its own (`Team.viewer`): where no entry names that participant, nor the viewer by another, it is the viewer's.
 */
export function readPersons(teams: readonly Team[], org: string, viewer?: string): ReadonlyMap<string, AgentReading> {
  const readings = new Map<string, AgentReading>()
  for (const team of teams) {
    if (team.view.org !== org) continue
    for (const participant of team.view.people) {
      const person = team.personParties.get(participant.id) ?? (viewer !== undefined && participant.id === team.viewer && !isNamedIn(team, viewer) ? viewer : undefined)
      if (person === undefined) continue
      const before = readings.get(person)
      // stand-in-ok(optional): a person seen for the first time has no names yet, and the name of this team is added to the ones already there
      const teamNames = new Map([...(before?.teamNames ?? []), [teamKey(team), participant.id]])
      // A team that does not know the state never takes the place of an earlier reading: a person is in several teams, and unknown is not an answer.
      const keeps = before !== undefined && participant.state === 'unknown'
      readings.set(person, keeps ? { ...before, teamNames } : { state: participant.state, since: participant.since, note: participant.status, teamNames })
    }
  }
  return readings
}

/** Whether an entry of the team already says which participant is `person`. */
const isNamedIn = (team: Team, person: string): boolean => [...team.personParties.values()].includes(person)
