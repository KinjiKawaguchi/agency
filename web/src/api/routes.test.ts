// @vitest-environment jsdom
import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { createApiClient } from './client'
import templates from '../../../testdata/route-templates.json' with { type: 'json' }
import { at, UnsafeSegment } from './routes'
import { activityCalls } from './calls/activity'
import { claimCalls } from './calls/claim'
import { metricsCalls } from './calls/metrics'
import { outcomesCalls } from './calls/outcomes'
import { ticketsCalls } from './calls/tickets'
import { usageCalls } from './calls/usage'
import { destinationCalls } from './calls/destinations'
import { deviceChangeCalls } from './calls/deviceChanges'

describe('the target of a route template', () => {
  it('builds the path from the template, each value as one path segment, and keeps the template for what is reported', () => {
    expect(at('GET /api/orgs/{org}/teams/{team}/view', { org: 'acme', team: 'app' })).toEqual({ route: 'GET /api/orgs/{org}/teams/{team}/view', path: '/api/orgs/acme/teams/app/view' })
    expect(at('GET /api/me')).toEqual({ route: 'GET /api/me', path: '/api/me' })
    expect(at('DELETE /api/push/subscriptions/{id}', { id: 'a/b c?' }).path).toBe('/api/push/subscriptions/a%2Fb%20c%3F')
  })

  it('writes the query, each value encoded, and leaves out a value that is not there, never writing it as "undefined"', () => {
    expect(at('GET /api/metrics', {}, { days: 7, hourBuckets: 1 }).path).toBe('/api/metrics?days=7&hourBuckets=1')
    expect(at('GET /api/metrics', {}, { days: 1, hourBuckets: undefined }).path).toBe('/api/metrics?days=1')
    expect(at('GET /api/orgs/{org}/teams/{team}/activity', { org: 'acme', team: 'app' }, { since: '2026-11-24T10:00:00Z' }).path).toBe('/api/orgs/acme/teams/app/activity?since=2026-11-24T10%3A00%3A00Z')
    expect(at('GET /api/metrics', {}, {}).path).toBe('/api/metrics')
  })

  it('never has the values in the template that is reported', () => {
    expect(at('GET /api/orgs/{org}', { org: 'acme' }).route).not.toContain('acme')
  })

  it('refuses a part with no value, and a value with no part: a mistake of the code', () => {
    expect(() => at('GET /api/orgs/{org}/teams/{team}/view', { org: 'acme' })).toThrow('takes {org}, {team}')
    expect(() => at('GET /api/orgs/{org}', { org: 'acme', team: 'app' })).toThrow('takes {org}')
    expect(() => at('GET /api/me', { org: 'acme' })).toThrow('takes {}')
    expect(() => at('GET /api/orgs/{org}', { team: 'acme' })).toThrow('takes {org}')
  })
})

describe('a value that would not stay one path segment', () => {
  it.each([
    ['empty', ''],
    ['a dot', '.'],
    ['two dots', '..'],
  ])('refuses %s, whichever part it is', (_kind, value) => {
    expect(() => at('GET /api/orgs/{org}/teams/{team}/view', { org: value, team: 'app' })).toThrow(UnsafeSegment)
    expect(() => at('GET /api/orgs/{org}/teams/{team}/view', { org: 'acme', team: value })).toThrow(UnsafeSegment)
  })

  it('refuses a name that cannot be written in an address, in a part and in a query', () => {
    const lone = String.fromCharCode(0xd800)
    expect(() => at('GET /api/orgs/{org}', { org: `a${lone}` })).toThrow(UnsafeSegment)
    expect(() => at('GET /api/orgs/{org}/history', { org: 'acme' }, { after: `${lone}` })).toThrow(UnsafeSegment)
    expect(() => at('GET /api/orgs/{org}/history', { org: 'acme' }, { [lone]: 1 })).toThrow(UnsafeSegment)
    expect(at('GET /api/orgs/{org}', { org: '\u{1f600}' }).path).toBe('/api/orgs/%F0%9F%98%80')
  })

  it('says in its message that the name cannot be asked for', () => {
    expect(() => at('GET /api/orgs/{org}', { org: '..' })).toThrow('A name in the node’s answer cannot be asked for')
  })

  it('keeps a value that only has dots in it: it stays one segment', () => {
    expect(at('GET /api/orgs/{org}', { org: '...' }).path).toBe('/api/orgs/...')
    expect(at('GET /api/orgs/{org}', { org: '.a' }).path).toBe('/api/orgs/.a')
    expect(at('GET /api/orgs/{org}', { org: 'a..b' }).path).toBe('/api/orgs/a..b')
    expect(at('GET /api/orgs/{org}', { org: 0 }).path).toBe('/api/orgs/0')
  })

  it('is refused for every route of the node that has a part', () => {
    const withParts = templates.routes.filter((route) => route.includes('{'))
    expect(withParts.length).toBeGreaterThan(10)
    for (const route of withParts) {
      const names = [...route.matchAll(/\{([a-z]+)\}/g)].map((found) => String(found[1]))
      const values = Object.fromEntries(names.map((name) => [name, '..']))
      expect(() => at(route as `GET /api/${string}`, values), route).toThrow(UnsafeSegment)
    }
  })

  it('makes no request when a name from a node’s answer is one, and the call fails', async () => {
    const seen: string[] = []
    const api = createApiClient((request) => {
      seen.push(request.url)
      return Promise.resolve(new Response('{}', { status: 200, headers: { 'content-type': 'application/json' } }))
    })
    const answered = { org: 'acme', team: '..' }
    await expect(api.teamSnapshot(answered.org, answered.team)).rejects.toThrow(UnsafeSegment)
    await expect(api.calls(ticketsCalls).orgTickets('..')).rejects.toThrow(UnsafeSegment)
    // A call of a page that loads on demand that throws before it asks (this one is not an async function) fails as a call too: a rejection, not an exception at the caller.
    await expect(api.calls(usageCalls).usage('acme', '..', 7)).rejects.toThrow(UnsafeSegment)
    await expect(api.conversation('acme', '.', 'lead')).rejects.toThrow(UnsafeSegment)
    expect(seen).toEqual([])
  })

  it('leaves what a module gives that is not an object of calls as it is: a promise, nothing, a text', () => {
    const api = createApiClient(() => Promise.reject(new Error('not sent')))
    const promise = Promise.resolve('made at once')
    expect(api.calls(() => promise)).toBe(promise)
    expect(api.calls(() => null)).toBeNull()
    expect(api.calls(() => 'a text')).toBe('a text')
    expect(api.calls(() => 7)).toBe(7)
  })

  it('makes each call of an object of calls fail as a call: a rejection of an error, also for what is thrown that is not one', async () => {
    const api = createApiClient(() => Promise.reject(new Error('not sent')))
    const calls = api.calls(() => ({
      broken: (): Promise<string> => {
        throw new Error('before it asked')
      },
      odd: (): Promise<string> => {
        // eslint-disable-next-line @typescript-eslint/only-throw-error
        throw 'a text, not an error'
      },
      fine: (word: string) => Promise.resolve(`${word}!`),
    }))
    await expect(calls.broken()).rejects.toThrow('before it asked')
    await expect(calls.odd()).rejects.toBeInstanceOf(Error)
    await expect(calls.odd()).rejects.toMatchObject({ message: 'a text, not an error' })
    await expect(calls.fine('yes')).resolves.toBe('yes!')
  })
})

/** What the client asks for, as the node sees it: the method and the path with its query. */
async function asked(call: (api: ReturnType<typeof createApiClient>) => Promise<unknown>): Promise<string> {
  let seen = ''
  const api = createApiClient((request) => {
    const url = new URL(request.url, 'http://mock.local')
    seen = `${request.method} ${url.pathname}${url.search}`
    return Promise.resolve(new Response(JSON.stringify({}), { status: 200, headers: { 'content-type': 'application/json' } }))
  })
  await call(api).catch(() => undefined)
  return seen
}

describe('what each call of the client asks the node for', () => {
  // The paths the client asked for before its calls named their templates: a call must still ask for exactly this.
  const cases: ReadonlyArray<[string, (api: ReturnType<typeof createApiClient>) => Promise<unknown>, string]> = [
    ['me', (api) => api.me(), 'GET /api/me'],
    ['teamSnapshot', (api) => api.teamSnapshot('acme', 'app'), 'GET /api/orgs/acme/teams/app/view'],
    ['draftAsked', async (api) => api.calls((await import('./calls/orgDraft')).draftCalls).draftAsked('acme', 'once', new AbortController().signal), 'GET /api/orgs/acme/draft/asked/once'],
    ['draftBase', async (api) => api.calls((await import('./calls/orgDraft')).draftCalls).draftBase('acme', new AbortController().signal), 'GET /api/orgs/acme/draft'],
    ['orgDefinition', (api) => api.orgDefinition('acme'), 'GET /api/orgs/acme'],
    ['usage', (api) => api.calls(usageCalls).usage('acme', 'app', 7), 'GET /api/orgs/acme/teams/app/usage?days=7'],
    ['metrics', (api) => api.calls(metricsCalls).metrics(7, true), 'GET /api/metrics?days=7&hourBuckets=1'],
    ['metrics without buckets', (api) => api.calls(metricsCalls).metrics(30), 'GET /api/metrics?days=30'],
    ['activity', (api) => api.calls(activityCalls).activity('acme', 'app', '2026-11-24T10:00:00Z'), 'GET /api/orgs/acme/teams/app/activity?since=2026-11-24T10%3A00%3A00Z'],
    ['outcomes', (api) => api.calls(outcomesCalls).outcomes('acme', 30), 'GET /api/orgs/acme/outcomes?days=30'],
    ['readings', (api) => api.calls(outcomesCalls).readings('acme'), 'GET /api/orgs/acme/outcomes/readings'],
    ['numberHistory', (api) => api.calls(outcomesCalls).numberHistory('acme', 'revenue', 20), 'GET /api/orgs/acme/outcomes/observations?kpi=revenue&limit=20'],
    ['enterNumber', (api) => api.calls(outcomesCalls).enterNumber('acme', { kpi: 'revenue', date: '2026-11-24', value: 1 }), 'POST /api/orgs/acme/outcomes/observations'],
    ['decisions', (api) => api.decisions(10), 'GET /api/decisions?limit=10'],
    ['registerPushToken', (api) => api.registerPushToken({ token: 'ab', environment: 'sandbox', label: 'x' }), 'POST /api/push/tokens'],
    ['vapidKey', (api) => api.vapidKey(), 'GET /api/push/vapid'],
    ['pushSubscriptions', (api) => api.calls(destinationCalls).pushSubscriptions(), 'GET /api/push/subscriptions'],
    ['registerPushSubscription', (api) => api.registerPushSubscription({ endpoint: 'https://p.example/x', p256dh: 'a', auth: 'b', label: 'x' }), 'POST /api/push/subscriptions'],
    ['removePushSubscription', (api) => api.removePushSubscription('a b'), 'DELETE /api/push/subscriptions/a%20b'],
    ['devices', (api) => api.devices(), 'GET /api/devices'],
    ['requestDevice', (api) => api.calls(deviceChangeCalls).requestDevice({ label: 'x', publicKey: 'k' } as never), 'POST /api/devices/requests'],
    ['claimState', (api) => api.calls(claimCalls).claimState(), 'GET /api/claim'],
    ['about', (api) => api.about(), 'GET /api/about'],
    ['removePushToken', (api) => api.calls(destinationCalls).removePushToken('0123456789abcdef'), 'DELETE /api/push/tokens/0123456789abcdef'],
    // The page libraries' module builds its route when it is loaded, so this case loads it while it runs: a mutant of the route is put to this case.
    ['pageLibrary', async (api) => api.calls((await import('./calls/pageLibraries')).pageLibraryCalls).pageLibrary('https://unpkg.com/acme@1.0.0/a.js', new AbortController().signal), 'GET /api/page-libs?url=https%3A%2F%2Funpkg.com%2Facme%401.0.0%2Fa.js'],
  ]
  it.each(cases)('%s', async (_name, call, expected) => {
    expect(await asked(call)).toBe(expected)
  })
})

describe('the calls of the client, read from its source', () => {
  // The client's own calls, and the calls of each feature (`calls/`).
  const api = join(process.cwd(), 'src', 'api')
  const source = [join(api, 'client.ts'), ...readdirSync(join(api, 'calls')).filter((name) => name.endsWith('.ts')).map((name) => join(api, 'calls', name))].map((file) => readFileSync(file, 'utf8')).join('\n')
  const lines = source.split('\n').filter((line) => !/^\s*(\/\/|\*|\/\*)/.test(line))

  it('are all made through `at(`: no path is written out beside a template', () => {
    const written = lines.filter((line) => /['`]\/api\//.test(line) && !/\bat\('/.test(line) && !line.includes('shown-ok(route)'))
    // The one request that is not a call of the API: the probe that asks whether the sign-in is gone, which is not measured.
    expect(written.map((line) => line.trim())).toEqual([expect.stringContaining("url('/api/session')")])
  })

  it('name each template once in a form the node can know: a method, `/api/`, lower-case parts in braces, no value in it', () => {
    const templates = [...lines.join('\n').matchAll(/\bat\('([A-Z]+ \/api\/[^']*)'/g)].map((found) => found[1] ?? '')
    expect(templates.length).toBeGreaterThan(20)
    for (const template of templates) expect(template, template).toMatch(/^(GET|POST|PUT|DELETE) \/api\/[a-z]+(\/([a-z-]+|\{[a-z]+\}))*$/)
  })
})
