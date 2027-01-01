import { useQueryClient } from '@tanstack/react-query'
import { useCallback } from 'react'
import type { TeamSnapshot } from '@/api/clientApi'
import { useApi } from '@/api/context'
import { nextMoment, withMoves } from '@/api/moves'
import { meQuery, TEAM_FAILING_KEY, TEAM_KEY, type TeamResult } from '@/api/queries'
import { toTeam } from '@/api/teams'
import { canDecide, openItems, type DeskItem } from '@/entities/request'
import { useOutbox } from '@/entities/outbox'
import type { LastCheck } from '@/features/sign-decision'
import { requestWords } from '../../model/requestWords'

export class AnswerCheckError extends Error {
  constructor(readonly reason: 'changed' | 'gone' | 'otherAccount') {
    super(reason)
  }
}

const ANSWER_CHECK_MS = 3_000

/** Use the current request when the node can answer. Otherwise the answer can be kept for delivery later. */
async function readBeforeAnswer(read: (signal: AbortSignal) => Promise<TeamSnapshot>): Promise<TeamSnapshot | undefined> {
  const controller = new AbortController()
  let timer: number | undefined
  const deadline = new Promise<undefined>((resolve) => {
    timer = window.setTimeout(() => {
      resolve(undefined)
      controller.abort()
    }, ANSWER_CHECK_MS)
  })
  try {
    return await Promise.race([read(controller.signal), deadline])
  } catch {
    return undefined
  } finally {
    window.clearTimeout(timer)
  }
}

/** Verify the shown request when the node answers, after signing prerequisites have settled, and that the page still has the account that gave the answer. */
export function useCheckAnswer() {
  const api = useApi()
  const client = useQueryClient()
  const { moves } = useOutbox()
  return useCallback((item: DeskItem, account: string | undefined, canAnswer = canDecide): LastCheck => {
    const { org, team } = item.view
    const key = [...TEAM_KEY, org, team]
    const read = async (): Promise<void> => {
      const previous = client.getQueryData<TeamResult>(key)
      const hasGroups = previous?.status === 'ready' && previous.team.hasGroups === true
      const began = nextMoment()
      const snapshot = await readBeforeAnswer((signal) => api.teamSnapshot(org, team, hasGroups, signal))
      if (snapshot === undefined) return
      const fresh = toTeam(snapshot, hasGroups)
      // A request that is being taken back waits for the viewer as the list shows it, before the node has said so.
      const current = openItems([withMoves(fresh, began, moves)]).find((one) => one.key === item.key)
      const result = current === undefined || !canAnswer(current) ? 'gone' : requestWords(current.request) === requestWords(item.request) ? 'same' : 'changed'
      if (result === 'same') return
      // Show exactly what the check saw before letting the viewer answer again.
      await client.cancelQueries({ queryKey: key, exact: true })
      client.setQueryData<TeamResult>(key, { status: 'ready', team: fresh, began })
      client.setQueryData([...TEAM_FAILING_KEY, org, team], { error: null })
      throw new AnswerCheckError(result)
    }
    return {
      read,
      account: () => {
        if (account === undefined || client.getQueryData(meQuery(api).queryKey)?.account.id !== account) throw new AnswerCheckError('otherAccount')
        return account
      },
    }
  }, [api, client, moves])
}
