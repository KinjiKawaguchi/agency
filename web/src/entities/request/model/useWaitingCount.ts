import type { Waiting } from '@/shared/lib/navCount'
import { rootChangesOf } from '@/entities/root-change/@x/request'
import { useOutbox } from '@/entities/outbox/@x/request'
import { hasReplicaNotice } from '@/shared/replicaNotice'
import { useTeams } from '@/entities/team/@x/request'
import { openItems, waitingForViewer } from './items'
import { stoppedRequestsOf } from './stoppedRequests'

/** What waits in the inbox across every team, when the reads are complete. */
export function useWaiting(): Waiting {
  const read = useTeams()
  const { me, teams, isLoading, error } = read
  const { entries } = useOutbox()
  if (me === undefined || isLoading) return error === null ? { status: 'loading' } : { status: 'unknown' }
  if (error !== null || teams.some(({ source }) => hasReplicaNotice(source) && source.fetchedAt === undefined)) return { status: 'unknown' }
  const items = openItems(teams)
  const stopped = stoppedRequestsOf(read, items, entries)
  if (stopped.isUnknown) return { status: 'unknown' }
  return { status: 'known', count: waitingForViewer(stopped.rows, rootChangesOf(me), stopped.disclosures, (item) => item, stopped.backed).length }
}

/**
 * How many items wait for the viewer across every team, or undefined while that is not known for
 * certain: the account or a team is still loading, or a team could not be read.
 */
export function useWaitingCount(): number | undefined {
  const waiting = useWaiting()
  return waiting.status === 'known' ? waiting.count : undefined
}
