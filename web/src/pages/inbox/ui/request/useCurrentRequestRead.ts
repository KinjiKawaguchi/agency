import { useQueryClient } from '@tanstack/react-query'
import { useRef, useState } from 'react'
import { useApi } from '@/api/context'
import { nextMoment } from '@/api/moves'
import { TEAM_FAILING_KEY, TEAM_KEY, type TeamResult } from '@/api/queries'
import { toTeam } from '@/api/teams'
import { hasReplicaNotice } from '@/shared/replicaNotice'

/** A failed answer is kept until a new team read establishes what can be opened. */
export function useCurrentRequestRead(org: string, team: string, onRead: () => void) {
  const api = useApi()
  const client = useQueryClient()
  const reading = useRef(false)
  const [state, setState] = useState<'idle' | 'reading' | 'failed'>('idle')

  const read = async (): Promise<void> => {
    if (reading.current) return
    reading.current = true
    setState('reading')
    const queryKey = [...TEAM_KEY, org, team]
    try {
      const previous = client.getQueryData<TeamResult>(queryKey)
      const hasGroups = previous?.status === 'ready' && previous.team.hasGroups === true
      const began = nextMoment()
      const snapshot = await api.teamSnapshot(org, team, hasGroups)
      if (snapshot.source.kind === 'replica' && (snapshot.source.fetchedAt === undefined || hasReplicaNotice(snapshot.source))) {
        setState('failed')
        return
      }
      // A read that started earlier must not replace the result of the explicit read.
      await client.cancelQueries({ queryKey, exact: true })
      client.setQueryData<TeamResult>(queryKey, { status: 'ready', team: toTeam(snapshot, hasGroups), began })
      client.setQueryData([...TEAM_FAILING_KEY, org, team], { error: null })
      setState('idle')
      onRead()
    } catch {
      setState('failed')
    } finally {
      reading.current = false
    }
  }
  return { read, state }
}
