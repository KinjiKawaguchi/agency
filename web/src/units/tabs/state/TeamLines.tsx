import { Link } from '@tanstack/react-router'
import { useI18n } from '../../../i18n'
import { ReplicaNotice } from '../../../shared/ReplicaNotice'
import { Skeleton } from '../../../shared/Skeleton'
import { TeamFailed } from '../../../shared/TeamFailed'
import type { TeamLine } from './participants'
import '../../../i18n/areas/unitParticipants'

/**
 * What each team of the unit says of itself: how many of its participants are working, and how many wait for the viewer's answer (a link to the requests of that team). A copied
 * view says how old it is; a team that could not be read says so and is not counted, and one still being read is a placeholder, never "0 of 0".
 */
export function TeamLines({ lines }: { lines: readonly TeamLine[] }) {
  const { t } = useI18n()
  const words = t.unitParticipants
  return (
    <div className="us-teams">
      {lines.map((line) => (
        // Stryker disable next-line StringLiteral: the key of a list item, which no behaviour reads.
        <div key={`${line.org}/${line.team}`} className="us-team">
          <b className="us-team-name">{line.label}</b>
          {line.status === 'loading' ? <Skeleton kind="short" /> : null}
          {line.status === 'failed' ? <TeamFailed org={line.org} team={line.team} failure={line.failure} /> : null}
          {line.status === 'ready' ? (
            <>
              <span className="us-team-count">{words.summary(line.working, line.total)}</span>
              {line.waitingOnYou === 0 ? null : (
                <Link className="us-team-waiting" to="/desk" search={{ team: `${line.org}/${line.team}` }}>
                  {words.waitingOnYou(line.waitingOnYou)}
                </Link>
              )}
              <ReplicaNotice source={line.source} />
            </>
          ) : null}
        </div>
      ))}
    </div>
  )
}
