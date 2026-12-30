import type { Me } from '@/api/clientApi'
import { sampleTeamView, type TeamRequest } from '@/api/teamview'
import { requestKey, withoutDecided, type Team } from '@/api/teams'
import { buildEnvelope } from '@/device/envelope'
import { createMockNode } from '@/mock/node'
import type { KeptDecision } from '@/outbox/entry'
import { keptKey } from '@/outbox/hiddenKeys'
import { teamOf } from '@/test/views'
import { openItems } from './items'
import { stoppedRequestsOf } from './stoppedRequests'

const node = createMockNode()
const me = await (await node.handle(new Request('http://mock.local/api/me'))).json() as Me
const team = teamOf(sampleTeamView)
const request = team.view.requests.find(({ id }) => id === 'r-20261124-113000-c3d4') as TeamRequest
const KEY = requestKey(team.view, request)
const AT = '2026-11-27T01:00:00Z'

function failed(id: string, choice?: string): KeptDecision {
  const answer = { org: team.view.org, team: team.view.team, answerWith: request.answerWith, title: request.title, text: 'The words', choice }
  const body = buildEnvelope({ answer, account: 'alice', id, at: new Date(AT) })
  return {
    kind: 'answer', id, org: answer.org, team: answer.team, itemKey: KEY, itemTitle: request.title,
    text: answer.text, draft: { text: answer.text, choice: choice ?? null },
    envelope: { body, signer: 'test device', signature: 'unused' }, createdAt: AT, attempts: 1, phase: 'failed',
  }
}

const actionsFrom = (reported: Team, ...entries: KeptDecision[]) => openItems([withoutDecided(reported, new Set(entries.map(keptKey)))])

describe('stopped answers in the inbox read', () => {
  it('preserves the order and metadata of a backed row even with multiple kept failures', () => {
    const first = failed('first', 'approve')
    const second = failed('second', 'reject')
    const actions = actionsFrom(team, first, second)
    const stopped = stoppedRequestsOf({ me, reported: [team] }, actions, [first, second])
    expect(actions.some(({ key }) => key === KEY)).toBe(false)
    expect(stopped.rows).toEqual(openItems([team]))
    expect(stopped.backed.size).toBe(1)
    expect(stopped.backed.get(KEY)).toEqual(second)
    expect(stopped.disclosures).toEqual([])
  })

  it('keeps a failed comment independent of an actionable request with options', () => {
    const comment = failed('comment')
    const actions = actionsFrom(team, comment)
    const stopped = stoppedRequestsOf({ me, reported: [team] }, actions, [comment])
    expect(actions.some(({ key }) => key === KEY)).toBe(true)
    expect(stopped.backed.size).toBe(0)
    expect(stopped.disclosures).toEqual([comment])
  })

  it('backs a text-only answer to a request that has no options', () => {
    const view = { ...team.view, requests: team.view.requests.map((item) => item.id === request.id ? { ...item, options: [] } : item) }
    const reported = { ...team, view }
    const answer = failed('words')
    const stopped = stoppedRequestsOf({ me, reported: [reported] }, actionsFrom(reported, answer), [answer])
    expect(stopped.backed.get(KEY)).toEqual(answer)
    expect(stopped.disclosures).toEqual([])
  })

  it('needs a completed read to confirm the request is absent', () => {
    const answer = failed('answer', 'approve')
    const view = { ...team.view, requests: team.view.requests.filter(({ id }) => id !== request.id) }
    const reported = { ...team, view }
    const stale = { ...reported, source: { kind: 'replica' as const, triedAt: AT, fetchedAt: AT, error: 'Offline' } }
    for (const reports of [[], [stale]]) {
      const stopped = stoppedRequestsOf({ me, reported: reports }, openItems(reports), [answer])
      expect(stopped.disclosures).toEqual([])
      expect(stopped.isUnknown).toBe(true)
    }
    expect(stoppedRequestsOf({ me, reported: [reported] }, openItems([reported]), [answer]).disclosures).toEqual([answer])
  })
})
