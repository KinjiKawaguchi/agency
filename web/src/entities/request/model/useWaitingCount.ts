import type { Waiting } from '@/shared/lib/navCount'
import { rootChangesOf } from '@/rootchange/changes'
import { useOutbox } from '@/outbox/OutboxProvider'
import { hasReplicaNotice } from '@/shared/replicaNotice'
import { useTeams } from '@/teams/useTeams'
import { openItems, waitingForViewer } from './items'
import { isFailedAnswer } from './failedAnswer'

/** What waits in the inbox across every team, when the reads are complete. */
export function useWaiting(): Waiting {
  const { me, teams, isLoading, error } = useTeams()
  const { entries } = useOutbox()
  if (me === undefined || isLoading) return error === null ? { status: 'loading' } : { status: 'unknown' }
  if (error !== null || teams.some(({ source }) => hasReplicaNotice(source) && source.fetchedAt === undefined)) return { status: 'unknown' }
  return { status: 'known', count: waitingForViewer(openItems(teams), rootChangesOf(me), entries.filter(isFailedAnswer), (item) => item).length }
}

/**
 * How many items wait for the viewer across every team, or undefined while that is not known for
 * certain: the account or a team is still loading, or a team could not be read.
 */
export function useWaitingCount(): number | undefined {
  const waiting = useWaiting()
  return waiting.status === 'known' ? waiting.count : undefined
}
