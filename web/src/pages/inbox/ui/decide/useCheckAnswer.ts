import { useQueryClient } from '@tanstack/react-query'
import { useCallback } from 'react'
import type { Me } from '@/api/clientApi'
import { useApi } from '@/api/context'
import { meQuery, TEAM_FAILING_KEY, TEAM_KEY, type TeamResult } from '@/api/queries'
import { toTeam } from '@/api/teams'
import { canDecide, openItems, type DeskItem } from '@/entities/request'
import { hasReplicaNotice } from '@/shared/replicaNotice'
import { requestWords } from '../../model/requestWords'

export class AnswerCheckError extends Error {
  constructor(readonly reason: 'changed' | 'gone' | 'unreadable') {
    super(reason)
  }
}

/** Read the request after signing prerequisites have settled, so the signature covers the proposal that was shown. */
export function useCheckAnswer() {
  const api = useApi()
  const client = useQueryClient()
  return useCallback((item: DeskItem, canAnswer = canDecide) => {
    const account = client.getQueryData(meQuery(api).queryKey)?.account.id
    const { org, team } = item.view
    const key = [...TEAM_KEY, org, team]
    return async (me: Me): Promise<void> => {
      if (account !== me.account.id) throw new AnswerCheckError('gone')
      const previous = client.getQueryData<TeamResult>(key)
      const hasGroups = previous?.status === 'ready' && previous.team.hasGroups === true
      const snapshot = await api.teamSnapshot(org, team, hasGroups)
      if (snapshot.source.kind === 'replica' && (snapshot.source.fetchedAt === undefined || hasReplicaNotice(snapshot.source))) throw new AnswerCheckError('unreadable')

      const fresh = toTeam(snapshot, hasGroups)
      const current = openItems([fresh]).find((one) => one.key === item.key)
      const result = current === undefined || !canAnswer(current) ? 'gone' : requestWords(current.request) === requestWords(item.request) ? 'same' : 'changed'
      if (result === 'same') return
      // Show exactly what the check saw before letting the viewer answer again.
      await client.cancelQueries({ queryKey: key, exact: true })
      client.setQueryData<TeamResult>(key, { status: 'ready', team: fresh })
      client.setQueryData([...TEAM_FAILING_KEY, org, team], { error: null })
      throw new AnswerCheckError(result)
    }
  }, [api, client])
}
