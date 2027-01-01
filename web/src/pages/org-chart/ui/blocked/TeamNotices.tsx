import { hasReplicaNotice } from '@/shared/replicaNotice'
import type { TroubledTeam } from '@/shared/useTeamsUnread'
import { WorkUnread } from '@/shared/WorkUnread'
import type { TeamLine } from './blockedOf'

/** A line's team, when it could not be read or is shown as a copy that could not be refreshed. */
function troubledOf(line: TeamLine): readonly TroubledTeam[] {
  const place = { org: line.org, team: line.team, label: line.label }
  if (line.status === 'failed') return [{ ...place, error: line.failure.error }]
  return line.status === 'ready' && hasReplicaNotice(line.source) ? [{ ...place, source: line.source }] : []
}

/**
 * What is said of the teams that could not be read as they are, above the work that cannot move: one line for all of them. A team being read has no line, and a team read from its
 * own node has nothing to say.
 */
export function TeamNotices({ lines }: { lines: readonly TeamLine[] }) {
  return <WorkUnread teams={lines.flatMap(troubledOf)} />
}
