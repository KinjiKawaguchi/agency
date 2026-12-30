import { useLayoutEffect, useRef } from 'react'
import { SignInExpiredError } from '@/api/session'
import { openItems, type DeskItem } from '@/entities/request'
import { hasReplicaNotice } from '@/shared/replicaNotice'
import type { Teams } from '@/teams/useTeams'

/** An answer filtered from the list and a read refused at sign-in are both different from a request the team no longer lists. */
export function useRequestRead(selected: string | undefined, read: Teams, current: DeskItem | undefined) {
  const names = ({ org, team }: { org: string; team: string }): boolean => selected?.startsWith(`${org}:${team}:`) === true
  const team = selected === undefined ? undefined : read.reported.find(({ view }) => names(view))
  const reported = current ?? (team === undefined ? undefined : openItems([team]).find((item) => item.key === selected))
  const isGone = reported === undefined && team !== undefined &&
    (team.source.kind === 'local' || (team.source.fetchedAt !== undefined && !hasReplicaNotice(team.source)))
  const waitingForSignIn = (read.me === undefined && read.error instanceof SignInExpiredError) ||
    read.unreadTeams.some((entry) => names(entry) && entry.failure.error instanceof SignInExpiredError)
  const last = useRef<DeskItem | undefined>(undefined)
  useLayoutEffect(() => {
    if (last.current?.key !== selected || isGone) last.current = undefined
    if (reported !== undefined) last.current = reported
  }, [isGone, reported, selected])
  const previous = waitingForSignIn && last.current?.key === selected ? last.current : undefined
  return { reported, previous, waitingForSignIn, isGone }
}
