import type { UnreadTeam } from '../../teams/useTeams'
import { TeamFailed } from '../../shared/TeamFailed'

/**
 * The teams whose requests could not be read, each by its name with the reason, when it is tried again and a button to try it now. The requests of the
 * other teams are listed below them: one team the node cannot read does not take the inbox with it.
 */
export function UnreadTeams({ teams, isManyOrgs, orgLabel }: { teams: readonly UnreadTeam[]; isManyOrgs: boolean; orgLabel: (org: string) => string }) {
  if (teams.length === 0) return null
  return (
    <div className="inbox-unread-teams">
      {teams.map((one) => (
        // Stryker disable next-line StringLiteral: the key of a list item, which no behaviour reads.
        <div key={`${one.org}/${one.team}`} className="inbox-unread-team">
          <b>{isManyOrgs ? `${orgLabel(one.org)} / ${one.label}` : one.label}</b>
          <TeamFailed org={one.org} team={one.team} failure={one.failure} />
        </div>
      ))}
    </div>
  )
}
