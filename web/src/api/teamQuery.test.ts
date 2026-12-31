import { QueryClient } from '@tanstack/react-query'
import { sampleTeamView } from './teamview'
import type { TeamSnapshot } from './clientApi'
import { ApiError, type ApiClient } from './client'
import { nextMoment } from './moves'
import { POLL_MS, TEAM_FAILING_KEY, TEAM_KEY, teamQuery, type TeamResult } from './queries'
import { createQueryClient } from './queryClient'

const snapshot: TeamSnapshot = { view: sampleTeamView, viewer: 'owner', mine: [], waitingOnViewer: [], source: { kind: 'local' } }

/** An API whose team reads answer from a script: a status to fail with, or the snapshot. */
function apiAnswering(script: Array<number | 'ok'>): { api: ApiClient; calls: () => number } {
  let calls = 0
  const api = {
    about: async () => ({ capabilities: [] }),
    teamSnapshot: () => {
      const next = script[Math.min(calls, script.length - 1)]
      calls += 1
      return next === 'ok' ? Promise.resolve(snapshot) : Promise.reject(new ApiError('The board has not been read yet.', next ?? 503))
    },
  } as unknown as ApiClient
  return { api, calls: () => calls }
}

const read = (client: QueryClient, api: ApiClient): Promise<TeamResult> => client.fetchQuery({ ...teamQuery(api, 'acme', 'app'), staleTime: 0 }) as Promise<TeamResult>

describe('a team read', () => {
  it('is tried again while the node says the view is not ready, and is ready once it is', async () => {
    const { api, calls } = apiAnswering([503, 503, 'ok'])
    const result = await read(createQueryClient([0, 0, 0]), api)
    expect(result.status).toBe('ready')
    expect(calls()).toBe(3)
  })

  it('keeps the moment the call that was answered was made, not the moment of the first try, nor of the answer', async () => {
    const { api } = apiAnswering([503, 'ok'])
    let made = 0
    const answer = api.teamSnapshot
    api.teamSnapshot = (...asked) => {
      made = nextMoment()
      return answer(...asked)
    }
    const before = nextMoment()
    const result = await read(createQueryClient([0]), api)
    if (result.status !== 'ready') throw new Error('expected a readable team')
    // One moment for each of the two tries, and one that the script takes as each call is made.
    expect([before, made, result.began]).toEqual([before, before + 4, before + 3])
  })

  it('is a failure, in the team’s place, only when the tries are used up', async () => {
    const { api, calls } = apiAnswering([503])
    const result = await read(createQueryClient([0, 0]), api)
    expect(result).toMatchObject({ status: 'failed', error: { message: 'The board has not been read yet.' } })
    expect(calls()).toBe(3)
  })

  it('does not try again an answer that will not change', async () => {
    const { api, calls } = apiAnswering([404])
    expect((await read(createQueryClient([0, 0]), api)).status).toBe('failed')
    expect(calls()).toBe(1)
  })

  it('keeps the view already shown when a refresh keeps failing, and shows the failure of a refusal', async () => {
    const client = createQueryClient([0])
    const good = apiAnswering(['ok'])
    expect((await read(client, good.api)).status).toBe('ready')
    const busy = apiAnswering([503])
    expect((await read(client, busy.api)).status).toBe('ready')
    expect(busy.calls()).toBe(2)
    const refused = apiAnswering([403])
    expect((await read(client, refused.api)).status).toBe('failed')
  })

  it('says it is failing from its fourth try (about 7 seconds in, with the waits of 1, 2 and 4), while the tries go on, and says it no more once it answers', async () => {
    const { api } = apiAnswering([503, 503, 503, 503, 503, 'ok'])
    const client = createQueryClient([0, 0, 0, 0, 0])
    const told: Array<string | null> = []
    client.getQueryCache().subscribe((event) => {
      if (event.type !== 'updated' || event.query.queryKey[0] !== TEAM_FAILING_KEY[0]) return
      const data = event.query.state.data as { error: Error | null } | undefined
      if (data !== undefined) told.push(data.error === null ? null : data.error.message)
    })
    await read(client, api)
    // The failures of the first three tries are not said (a read that fails for a moment is a read that is not ready yet); the fourth and fifth are, and the answer takes it back.
    expect(told).toEqual(['The board has not been read yet.', 'The board has not been read yet.', null])
  })

  it('says nothing of failing for a read that fails three times and answers', async () => {
    const { api } = apiAnswering([503, 503, 503, 'ok'])
    const client = createQueryClient([0, 0, 0, 0])
    await read(client, api)
    expect(client.getQueryData([...TEAM_FAILING_KEY, 'acme', 'app'])).toEqual({ error: null })
  })
})

describe('the poll of a team', () => {
  /** How often the poll reads the team after a read that answered `status` (or the view). */
  async function pollAfter(status: number | 'ok'): Promise<number | false | undefined> {
    const client = createQueryClient([])
    await read(client, apiAnswering([status]).api)
    const query = client.getQueryCache().find({ queryKey: [...TEAM_KEY, 'acme', 'app'] })
    const interval = teamQuery(apiAnswering(['ok']).api, 'acme', 'app').refetchInterval
    if (typeof interval !== 'function' || query === undefined) throw new Error('the poll of a team is decided by what its read answered')
    return interval(query as never)
  }

  it('reads again a team it read, and one whose failure may pass or may change', async () => {
    expect(await pollAfter('ok')).toBe(POLL_MS)
    expect(await pollAfter(503)).toBe(POLL_MS)
    expect(await pollAfter(403)).toBe(POLL_MS)
  })

  it('does not read again a team the node said is not there', async () => {
    expect(await pollAfter(404)).toBe(false)
  })

})

it.each([
  { capabilities: [], apart: false },
  { capabilities: ['requestTalk'], apart: false },
  { capabilities: ['requestHolds'], apart: false },
  { capabilities: ['requestTalk', 'requestHolds'], apart: true },
])('reads both groups only when offered together ($capabilities)', async ({ capabilities, apart }) => {
  const teamSnapshot = vi.fn(async () => snapshot)
  const api = { about: async () => ({ capabilities }), teamSnapshot } as unknown as ApiClient
  const client = createQueryClient([])
  client.setQueryData(['me'], { account: { id: 'owner' } })
  const result = await read(client, api)
  expect(teamSnapshot.mock.calls).toEqual([apart ? ['acme', 'app', true] : ['acme', 'app']])
  expect(result.status === 'ready' && result.team.hasGroups === true).toBe(apart)
})

it.each([true, undefined])('reads a hosted member’s groups from the viewer flag alone (%s)', async (supportsRequestGroups) => {
  const client = createQueryClient([])
  client.setQueryData(['me'], { guest: { member: 'guest', org: 'acme' }, supportsRequestGroups })
  const about = vi.fn()
  const teamSnapshot = vi.fn(async () => snapshot)
  const api = { about, teamSnapshot } as unknown as ApiClient
  const result = await read(client, api)
  expect(about).not.toHaveBeenCalled()
  expect(client.getQueryData(['about'])).toBeUndefined()
  expect(teamSnapshot.mock.calls).toEqual([supportsRequestGroups ? ['acme', 'app', true] : ['acme', 'app']])
  expect(result.status === 'ready' && result.team.hasGroups === true).toBe(supportsRequestGroups === true)
})

it('uses the ordinary list before the viewer is known and after a guest leaves the cache', async () => {
  const client = createQueryClient([0])
  const about = vi.fn()
  const teamSnapshot = vi.fn(async () => snapshot).mockRejectedValueOnce(new ApiError('Try again', 503))
  const api = { about, teamSnapshot } as unknown as ApiClient
  await read(client, api)
  client.setQueryData(['me'], { guest: { member: 'guest', org: 'acme' }, supportsRequestGroups: true })
  await read(client, api)
  client.removeQueries({ queryKey: ['me'] })
  await client.refetchQueries({ queryKey: [...TEAM_KEY, 'acme', 'app'] })
  expect(about).not.toHaveBeenCalled()
  expect(teamSnapshot.mock.calls).toEqual([
    ['acme', 'app'],
    ['acme', 'app'],
    ['acme', 'app', true],
    ['acme', 'app'],
  ])
})
