import { useState } from 'react'
import type { SnapshotSource } from '../api/clientApi'
import { ApiError } from '../api/errors'
import { useTeams } from '../api/queries'
import { SignInExpiredError } from '../api/session'

/** What the line at the top of the pane says, when it says anything. */
export type NodeNotice = { kind: 'offline' } | { kind: 'copy'; since: string } | { kind: 'unread' }

/** A read that did not reach the node. The node's own answers (`ApiError`) show it was reached, and an expired sign-in has a banner of its own. */
const isUnreachable = (error: Error | null): boolean => error !== null && !(error instanceof ApiError) && !(error instanceof SignInExpiredError)

const oldest = (times: readonly string[]): string => times.reduce((first, next) => (Date.parse(next) < Date.parse(first) ? next : first))

/**
 * One notice for the whole app, from the teams that have been read (a team still being read, or one that failed, is not among them: it has its own say). The node that cannot be reached
 * comes first, then a copy (with the oldest time of the copies), then a team that has never been read. `error` and `failing` are the reads of `useTeams`: the first is set once the tries
 * have failed and stays until a read works, the second while a read that failed more than once is still tried again, so one failed read says nothing.
 */
export function nodeNotice({ teams, error, failing }: { teams: ReadonlyArray<{ source: SnapshotSource }>; error: Error | null; failing: Error | null }): NodeNotice | undefined {
  if (isUnreachable(error) || isUnreachable(failing)) return { kind: 'offline' }
  const replicas = teams.flatMap((team) => (team.source.kind === 'replica' ? [team.source] : []))
  const times = replicas.flatMap((replica) => (replica.fetchedAt === undefined ? [] : [replica.fetchedAt]))
  if (times.length > 0) return { kind: 'copy', since: oldest(times) }
  return replicas.length > 0 ? { kind: 'unread' } : undefined
}

/**
 * The notice of the app now. A node that cannot be reached stays said until a read works: a read of the viewer that has never worked and is tried again drops its error while it is
 * tried (it is pending again), and the line must not go out and come back at every try. So once it says the node cannot be reached, it says it for as long as a read is still being made.
 */
export function useNodeNotice(): NodeNotice | undefined {
  const { teams, error, failing, isLoading } = useTeams()
  const notice = nodeNotice({ teams, error, failing })
  const [isHeld, setIsHeld] = useState(false)
  const isOffline = notice?.kind === 'offline' || (isHeld && isLoading)
  if (isOffline !== isHeld) setIsHeld(isOffline)
  return isOffline ? { kind: 'offline' } : notice
}
