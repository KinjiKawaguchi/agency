import { hasReplicaNotice, ReplicaNotice } from '../../../shared/ReplicaNotice'
import { Skeleton } from '../../../shared/Skeleton'
import { TeamFailed } from '../../../shared/TeamFailed'
import type { TeamLine } from './participants'

/** Whether a team has anything to say of itself: that it has not answered yet, that it could not be read, or that its view is a copy that says why. A team read from its own node says nothing. */
const hasSomethingToSay = (line: TeamLine): boolean => line.status !== 'ready' || hasReplicaNotice(line.source)

/**
 * What a team of the unit says of itself when its participants are not all there is to say: a team still being read is a placeholder, one that could not be read says so and is
 * not counted, and a copied view says how old it is. A team that was read from its own node has no line.
 */
export function TeamLines({ lines }: { lines: readonly TeamLine[] }) {
  const said = lines.filter(hasSomethingToSay)
  if (said.length === 0) return null
  return (
    <div className="us-teams">
      {said.map((line) => (
        // Stryker disable next-line StringLiteral: the key of a list item, which no behaviour reads.
        <div key={`${line.org}/${line.team}`} className="us-team">
          <b className="us-team-name">{line.label}</b>
          {line.status === 'loading' ? <Skeleton kind="short" /> : null}
          {line.status === 'failed' ? <TeamFailed org={line.org} team={line.team} failure={line.failure} /> : null}
          {line.status === 'ready' ? <ReplicaNotice source={line.source} /> : null}
        </div>
      ))}
    </div>
  )
}
