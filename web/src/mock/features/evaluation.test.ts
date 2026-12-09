import { STILL_READING } from '../../api/stillReading'
import { createMockNode } from '../node'
import { failure, type FeatureContext } from './feature'
import { startFeatures, type FeatureOptions } from './index'

const now = new Date('2026-11-25T12:00:00Z')
const context: FeatureContext = {
  now,
  views: () => new Map(),
  teamView: () => failure(404, 'No such team.'),
  teamsOf: (org) => (org === 'acme' ? ['app', 'site'] : undefined),
  readWrite: async () => failure(403, 'missing or wrong write token'),
  deviceIds: () => new Set(),
  onDeviceRemoved: () => undefined,
}
const ask = (path: string, method = 'GET') => new Request(`http://mock.local${path}`, { method })
const answerOf = (path: string, options: FeatureOptions, method = 'GET') => startFeatures(options, context).answer(ask(path, method), new URL(`http://mock.local${path}`))
const bodyOf = async (response: Response | undefined): Promise<{ teams?: Array<{ team: string; participants?: unknown }>; unavailable?: unknown; error?: string }> => (await response?.json()) as never

describe('the evaluation and the effort of an org, as the node reads them', () => {
  it('has the effort as a capability when the node has the evaluation, unless it is made without it', () => {
    const capabilities = (options: FeatureOptions) => startFeatures(options, context).capabilities
    expect(capabilities({ evaluation: true })).toContain('effort')
    expect(capabilities({ evaluation: true, effort: true })).toContain('effort')
    expect(capabilities({ evaluation: true, effort: false })).not.toContain('effort')
    expect(capabilities({ effort: true })).not.toContain('effort')
    expect(capabilities({})).not.toContain('effort')
  })

  it('answers both routes for a node with the evaluation, over the days asked, and a read only', async () => {
    for (const route of ['evaluation', 'effort']) {
      const answer = await answerOf(`/api/orgs/acme/${route}?days=7`, { evaluation: true })
      expect(answer?.status, route).toBe(200)
      expect(((await answer?.json()) as { days: number }).days, route).toBe(7)
      expect(await answerOf(`/api/orgs/acme/${route}`, { evaluation: true }, 'POST'), route).toBeUndefined()
    }
  })

  it('answers with the node’s words while it is off, and with the status it is made to fail with before it looks at anything else', async () => {
    for (const route of ['evaluation', 'effort']) {
      const off = await answerOf(`/api/orgs/acme/${route}`, {})
      expect([off?.status, await bodyOf(off)], route).toEqual([404, { error: 'The evaluation is not available.' }])
      expect((await answerOf(`/api/orgs/nobody/${route}?days=0`, { evaluationFailsWith: 503 }))?.status, route).toBe(503)
      expect((await answerOf(`/api/orgs/acme/${route}`, { evaluation: true, evaluationFailsWith: 502 }))?.status, route).toBe(502)
    }
  })

  it('refuses an org that is not there (404) and days out of range (400), the org first', async () => {
    for (const route of ['evaluation', 'effort']) {
      const missing = await answerOf(`/api/orgs/nobody/${route}?days=0`, { evaluation: true })
      expect([missing?.status, await bodyOf(missing)], route).toEqual([404, { error: 'No such organization.' }])
      for (const days of ['0', '91', '1.5', 'x']) expect((await answerOf(`/api/orgs/acme/${route}?days=${days}`, { evaluation: true }))?.status, `${route} ${days}`).toBe(400)
    }
  })

  it('answers the effort route 404 for a node made without it, and the evaluation route as usual', async () => {
    expect([(await answerOf('/api/orgs/acme/effort', { evaluation: true, effort: false }))?.status, (await answerOf('/api/orgs/acme/evaluation', { evaluation: true, effort: false }))?.status]).toEqual([404, 200])
  })

  it('carries each team’s participants only when the node is made to', async () => {
    expect((await bodyOf(await answerOf('/api/orgs/acme/evaluation', { evaluation: true, participants: true }))).teams?.every((team) => team.participants !== undefined)).toBe(true)
    expect((await bodyOf(await answerOf('/api/orgs/acme/evaluation', { evaluation: true }))).teams?.some((team) => team.participants !== undefined)).toBe(false)
  })

  it('leaves out a team that cannot answer, and says why', async () => {
    for (const route of ['evaluation', 'effort']) {
      const body = await bodyOf(await answerOf(`/api/orgs/acme/${route}`, { evaluation: true, evaluationUnavailableTeam: 'site' }))
      expect([body.teams?.map((team) => team.team), body.unavailable], route).toEqual([['app'], [{ team: 'site', reason: 'Its node did not answer.', code: 'couldNotReach' }]])
    }
  })

  it('lists a team as still being read for the first answers of the evaluation only, and then answers with it; the effort neither counts nor is counted', async () => {
    const node = startFeatures({ evaluation: true, evaluationUnavailableTeam: 'site', evaluationStillReading: 2 }, context)
    const read = async (route: string) => bodyOf(await node.answer(ask(`/api/orgs/acme/${route}`), new URL(`http://mock.local/api/orgs/acme/${route}`)))
    const first = await read('evaluation')
    expect([first.teams?.map((team) => team.team), first.unavailable]).toEqual([['app'], [{ team: 'site', reason: STILL_READING }]])
    // The effort is of a team that is read, and it does not use up a read of the evaluation.
    expect((await read('effort')).teams?.map((team) => team.team)).toEqual(['app', 'site'])
    expect((await read('evaluation')).unavailable).toEqual([{ team: 'site', reason: STILL_READING }])
    const done = await read('evaluation')
    expect([done.teams?.map((team) => team.team), (done as { unavailable: unknown }).unavailable]).toEqual([['app', 'site'], []])
  })

  it('keeps the count for a node, not for a request: a node of its own starts it again', async () => {
    const options = { evaluation: true, evaluationUnavailableTeam: 'site', evaluationStillReading: 1 }
    for (const node of [createMockNode(options), createMockNode(options)]) {
      const first = await (await node.handle(ask('/api/orgs/acme/evaluation'))).json()
      expect((first as { unavailable: unknown[] }).unavailable).toHaveLength(1)
      expect(((await (await node.handle(ask('/api/orgs/acme/evaluation'))).json()) as { unavailable: unknown[] }).unavailable).toHaveLength(0)
    }
  })

  it('looks the org up among the teams the node says it has, and the team views of the node are no part of it', async () => {
    const node = createMockNode({ evaluation: true, now })
    const listed = ((await (await node.handle(ask('/api/me'))).json()) as { orgs: Array<{ id: string; teams: Array<{ id: string }> }> }).orgs[0]
    const evaluation = await bodyOf(await node.handle(ask('/api/orgs/acme/evaluation')))
    expect(evaluation.teams?.map((team) => team.team)).toEqual(listed?.teams.map((team) => team.id))
  })
})
