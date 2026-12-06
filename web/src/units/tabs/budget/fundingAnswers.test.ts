// @vitest-environment jsdom
import { budgetFunding } from '../../../test/unitBudget'
import { readBudgetFunding } from './fundingAnswers'
import { fundingFor } from './funding'
import { createApiClient, SIGN_IN_AGAIN } from '../../../api/client'
import { SignInExpiredError } from '../../../api/session'

describe('funding for a unit budget', () => {
  it('reads only the consumed progress fields and keeps refused nodes distinct from empty sources', () => {
    expect(readBudgetFunding(budgetFunding)).toEqual(budgetFunding)
    for (const state of [{ state: 'notShown' }, { state: 'notOffered', release: '1.0' }, { state: 'unreachable', reason: 'no answer' }]) {
      const node = { node: { origin: 'https://away.example.test', label: 'Away' }, isHome: false, ...state }
      expect(readBudgetFunding({ ...budgetFunding, funding: { nodes: [budgetFunding.funding.nodes[0], node] } }).funding.nodes[1]).toEqual(node)
    }
  })
  it('cuts the reason a node could not be read, which the other node wrote, at 200 characters', () => {
    const node = { node: { origin: 'https://away.example.test', label: 'Away' }, isHome: false, state: 'unreachable', reason: `${'because '.repeat(60)}end` }
    expect(readBudgetFunding({ ...budgetFunding, funding: { nodes: [budgetFunding.funding.nodes[0], node] } }).funding.nodes[1]).toEqual({ ...node, reason: `${'because '.repeat(25).trimEnd()}…` })
  })
  it.each([
    {}, { ...budgetFunding, funding: {} }, { ...budgetFunding, thresholds: undefined },
    { ...budgetFunding, thresholds: [{ source: 'plan', sevenDayThreshold: -1 }] },
    { ...budgetFunding, thresholds: [{ source: 'plan', sevenDayThreshold: 0 }] },
    { ...budgetFunding, thresholds: [{ source: 'plan', sevenDayThreshold: 101 }] },
    { ...budgetFunding, thresholds: [{ source: 'plan', sevenDayThreshold: 80.5 }] },
    { ...budgetFunding, thresholds: [...budgetFunding.thresholds, ...budgetFunding.thresholds] },
    { ...budgetFunding, funding: { nodes: budgetFunding.funding.nodes.filter(one => !one.isHome) } },
  ])('refuses a missing or malformed value rather than showing a default: %j', raw => {
    expect(() => readBudgetFunding(raw)).toThrow()
  })
  it.each([
    { state: 'future' }, { isHome: 'yes' }, { sources: undefined },
    { sources: [{ id: 'plan', label: 'Plan', kind: 'subscription', sameAs: [], windows: [{ name: 'sevenDay', lengthHours: 5, utilization: 10, resetsAt: '2026-12-07T00:00:00Z' }] }] },
    { sources: [{ id: 'plan', label: 'Plan', kind: 'subscription', sameAs: [], windows: [{ name: 'sevenDay', lengthHours: 168, utilization: -1, resetsAt: '2026-12-07T00:00:00Z' }] }] },
  ])('refuses a malformed node or window: %j', change => {
    expect(() => readBudgetFunding({ ...budgetFunding, funding: { nodes: [{ ...budgetFunding.funding.nodes[0], ...change }] } })).toThrow()
  })
  it('uses the existing authenticated transport and checks its answer', async () => {
    const paths: string[] = []
    const api = createApiClient(async request => { paths.push(new URL(request.url).pathname + new URL(request.url).search); return Response.json(budgetFunding) })
    expect(await fundingFor(api, 'acme')).toEqual(budgetFunding)
    expect(paths).toEqual(['/api/orgs/acme/progress?days=7'])
  })
  it('keeps lazy reads on the client session and telemetry paths', async () => {
    const sample = vi.fn()
    const listener = vi.fn()
    const api = createApiClient(async () => Response.json({ error: SIGN_IN_AGAIN }, { status: 401 }), undefined, { onSample: sample })
    api.onSession(listener)
    expect(api).not.toHaveProperty('budgetFunding')
    await expect(fundingFor(api, 'acme')).rejects.toBeInstanceOf(SignInExpiredError)
    expect(listener).toHaveBeenCalledWith('expired')
    expect(sample).not.toHaveBeenCalled()
  })
  it('uses the client timing and rejects malformed answers and invalid routes as failed calls', async () => {
    const send = vi.fn(async () => Response.json({}))
    const sample = vi.fn()
    const api = createApiClient(send, undefined, { onSample: sample })
    await expect(fundingFor(api, 'acme')).rejects.toMatchObject({ status: 503 })
    expect(sample).toHaveBeenCalledWith(expect.objectContaining({ route: 'GET /api/orgs/{org}/progress', status: '2xx' }))
    send.mockClear()
    await expect(fundingFor(api, '..')).rejects.toThrow()
    expect(send).not.toHaveBeenCalled()
  })

})
