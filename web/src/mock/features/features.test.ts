import about from '../../../../testdata/about.sample.json' with { type: 'json' }
import { createMockNode } from '../node'
import { sampleTeamView, type TeamView } from '../../api/teamview'
import { UNREADABLE_TEAM } from '../fixtures'
import { activityFor, MAX_EVENTS } from '../activity'
import { isRefusedToGuest } from '../guest'
import { failure, json, type FeatureContext, type MockFeature } from './feature'
import { createRegistry, isOwnerRoute, optionsFromQuery, queryOfFeatures, startFeatures, type FeatureOptions } from './index'

/**
 * What each feature of the mock node is, asked the same way of all of them: this holds the contract of `MockFeature`, so that a new feature that
 * has the module and the line in `index.ts` is held to it as the others are. Each row is a feature, with how to switch it on, the one route it
 * answers, what a test asks of the node to switch it on, and what the running node reads of that.
 */
const FEATURES = [
  { capability: 'budget', options: { budget: true as const }, path: '/api/orgs/acme/teams/app/budget', asked: { budgetState: 'over' }, query: [['budgetState', 'over']], readFrom: 'evaluation=1&budgetState=over', read: { budget: { app: { team: { state: 'over' } } } } },
  { capability: 'orgChart', options: { chart: 'sample' as const }, path: '/api/orgs/acme/chart', asked: { chart: 'sample' as const }, query: [['chart', '1']], readFrom: 'chart=1', read: { chart: 'sample' } },
  { capability: 'convergence', options: { convergence: true as const }, path: '/api/orgs/acme/convergence', asked: { convergence: true }, query: [['convergence', '1']], readFrom: 'convergence=1', read: { convergence: true } },
  { capability: 'history', options: { history: 3 }, path: '/api/orgs/acme/history', asked: { history: 3 }, query: [['history', '3']], readFrom: 'history=3', read: { history: 3 } },
  { capability: 'kpiSources', options: { kpiSources: true as const }, path: '/api/orgs/acme/kpi-sources', asked: { kpiSources: true }, query: [['kpiSources', '1']], readFrom: 'kpiSources=1', read: { kpiSources: true } },
  { capability: 'members', options: { members: true as const }, path: '/api/orgs/acme/members', asked: { members: true }, query: [['members', '1']], readFrom: 'members=1', read: { members: true } },
  { capability: 'plugins', options: { plugins: 'sample' as const }, path: '/api/plugins', asked: { plugins: 'sample' as const }, query: [['plugins', '1']], readFrom: 'plugins=1', read: { plugins: 'sample' } },
  { capability: 'tickets', options: { tickets: true as const }, path: '/api/orgs/acme/tickets', asked: { tickets: true }, query: [['tickets', '1']], readFrom: 'tickets=1', read: { tickets: true } },
  { capability: 'unitReadings', options: { unitReadings: true as const, outcomes: true as const }, path: '/api/orgs/acme/units/app/readings', asked: { unitReadings: true }, query: [['unitReadings', '1']], readFrom: 'unitReadings=1', read: { unitReadings: true } },
  { capability: 'timelines', options: { timelines: true as const }, path: '/api/orgs/acme/teams/app/timelines', asked: { timelines: true }, query: [['timelines', '1']], readFrom: 'timelines=1', read: { timelines: true } },
]

/** Capabilities of features whose route the node does not serve yet: the mock says them, the node's sample of its `about` does not list them, and a line here that the sample then lists is stale. */
const NOT_YET_LISTED: readonly string[] = []

const ask = (path: string) => new Request(`http://mock.local${path}`)
const now = new Date('2026-11-25T12:00:00Z')
const app = { ...sampleTeamView, org: 'acme', team: 'app' }
/** What a feature is given of its node: the team view of `acme/app`, and a write the node would refuse. */
const context: FeatureContext = {
  now,
  views: () => new Map([['acme/app', app]]),
  teamView: (org, team) => (org === 'acme' && team === 'app' ? app : failure(404, 'No such team.')),
  teamsOf: (org) => (org === 'acme' ? ['app', 'site'] : undefined),
  readWrite: async () => failure(403, 'missing or wrong write token'),
  deviceIds: () => new Set(),
  onDeviceRemoved: () => undefined,
}
const resolvedOff = { evaluation: false, activity: false, outcomes: false, usage: false, participants: false, webPush: false, webPushFailing: false }
const capabilitiesOf = (options: FeatureOptions): readonly string[] => startFeatures(options, context).capabilities
const answerOf = (request: Request, options: FeatureOptions): Promise<Response | undefined> => startFeatures(options, context).answer(request, new URL(request.url))

describe.each(FEATURES)('the $capability feature of the mock node', ({ capability, options, path, asked, query, readFrom, read }) => {
  it('says its capability when it is on, and only then', () => {
    expect(capabilitiesOf(options)).toContain(capability)
    expect(capabilitiesOf({})).not.toContain(capability)
  })

  it('answers its route when it is on, and does not when it is off: the node then answers 404 as one without it does', async () => {
    expect((await answerOf(ask(path), options))?.status).toBe(200)
    expect(await answerOf(ask(path), {})).toBeUndefined()
    expect((await createMockNode().handle(ask(path))).status).toBe(404)
  })

  it('answers a read of its route only: any other method on it is left to the node', async () => {
    for (const method of ['POST', 'PUT', 'DELETE']) {
      const request = new Request(`http://mock.local${path}`, { method })
      expect(await answerOf(request, options), method).toBeUndefined()
    }
  })

  it('leaves what is not its route to the others', async () => {
    expect(await answerOf(ask('/api/nothing-of-it'), options)).toBeUndefined()
  })

  it('has its route among the owner’s, which a hosted member is refused', async () => {
    expect(isOwnerRoute(path)).toBe(true)
    expect((await createMockNode({ ...options, guest: { member: 'dave', label: 'Dave' } }).handle(ask(path))).status).toBe(403)
  })

  it('is asked for by a test and read by the running node in the same terms', () => {
    expect(queryOfFeatures(asked)).toEqual(expect.arrayContaining(query))
    expect(optionsFromQuery(new URLSearchParams(readFrom), { ...resolvedOff, evaluation: readFrom.includes('evaluation=1') })).toMatchObject(read)
    expect(optionsFromQuery(new URLSearchParams(''), resolvedOff)).not.toHaveProperty(Object.keys(options)[0] ?? '')
  })

  it('names a capability that the node itself lists (the sample of its `about`), so that the mock says nothing the node does not, but for a route the node does not serve yet', () => {
    if (NOT_YET_LISTED.includes(capability)) expect(about.capabilities).not.toContain(capability)
    else expect(about.capabilities).toContain(capability)
  })
})

describe('the features together', () => {
  it('say each capability once, and the routes of the features are not each other’s', async () => {
    const said = capabilitiesOf({ budget: true, chart: 'sample', history: 1, members: true, tickets: true })
    expect(new Set(said).size).toBe(said.length)
    for (const one of FEATURES) for (const other of FEATURES) if (one !== other) expect(await answerOf(ask(one.path), other.options)).toBeUndefined()
  })
})

/** The moment the activity feed is read at, an hour after its `since` below: the feed is built from `since` to the clock, so a test that reads the real clock costs more with every day that passes. */
const feedClock = () => Date.parse('2026-11-25T12:00:00Z')

/**
 * The features that are not a capability of the node: the owner's numbers and the activity feed. They say no capability, and while they are off their routes
 * answer with the node's own words, so what they have in common is held here, as the others' is held above.
 */
const WITHOUT_CAPABILITY = [
  { name: 'outcomes', options: { outcomes: true }, off: { status: 403, error: 'Only the owner reads these numbers.' }, fails: { outcomesFailWith: 503 }, path: '/api/orgs/acme/outcomes', asked: { outcomes: true }, query: [['outcomes', '1']] },
  { name: 'usage', options: { usage: true }, off: { status: 404, error: 'Token usage is not available.' }, fails: { usageFailsWith: 503 }, path: '/api/orgs/acme/teams/app/usage', asked: { usage: true }, query: [['usage', '1']] },
  { name: 'activity', options: { activity: true }, off: { status: 404, error: 'The activity is not available.' }, fails: { activityFailsWith: 502 }, path: '/api/orgs/acme/teams/app/activity?since=2026-11-25T11:00:00Z', asked: { activity: true }, query: [['activity', '1']] },
] as const

describe.each(WITHOUT_CAPABILITY)('the $name feature of the mock node, which is no capability of the node', ({ options, off, fails, path, asked: askedOf, query }) => {
  it('says no capability, on or off, and answers its route when on', async () => {
    expect(capabilitiesOf(options)).toEqual([])
    expect((await answerOf(ask(path), { ...options, activityClock: feedClock }))?.status).toBe(200)
  })

  it('answers its route with the node’s words while it is off, and with the status it is made to fail with', async () => {
    const refused = await answerOf(ask(path), {})
    expect([refused?.status, await refused?.json()]).toEqual([off.status, { error: off.error }])
    expect((await answerOf(ask(path), { ...options, ...fails }))?.status).toBe(Object.values(fails)[0])
  })

  it('has its route among the owner’s, which a hosted member is refused, and is asked for in the same terms by a test and the running node', async () => {
    expect(isOwnerRoute(new URL(`http://mock.local${path}`).pathname)).toBe(true)
    expect((await createMockNode({ ...options, guest: { member: 'dave', label: 'Dave' } }).handle(ask(path))).status).toBe(403)
    expect(queryOfFeatures(askedOf)).toEqual(expect.arrayContaining([...query]))
    expect(optionsFromQuery(new URLSearchParams(''), { ...resolvedOff, [Object.keys(options)[0] ?? '']: true })).toMatchObject(options)
    expect(optionsFromQuery(new URLSearchParams(''), resolvedOff)).not.toHaveProperty(Object.keys(options)[0] ?? '')
  })
})

describe('the push features of the mock node', () => {
  it('says each of webPush, pushDevice and teamNodeNotices by its own option, and none by another', () => {
    expect(capabilitiesOf({ webPush: true })).toEqual(['webPush'])
    expect(capabilitiesOf({ pushDevice: true })).toEqual(['pushDevice'])
    expect(capabilitiesOf({ teamNodeNotices: true })).toEqual(['teamNodeNotices'])
    expect(capabilitiesOf({ unitNotices: true })).toEqual(['unitNotices'])
    expect(capabilitiesOf({ webPushFailing: true })).toEqual([])
  })

  it('says prioritize and richRequests by their own options, asked for by a running node and a test as the query says', () => {
    expect(capabilitiesOf({ prioritize: true })).toEqual(['prioritize'])
    expect(capabilitiesOf({ richRequests: true })).toEqual(['richRequests'])
    expect(capabilitiesOf({})).toEqual([])
    expect(optionsFromQuery(new URLSearchParams('richRequests=1&prioritize=1'), resolvedOff)).toMatchObject({ richRequests: true, prioritize: true })
    expect(queryOfFeatures({ richRequests: true, prioritize: true })).toEqual(expect.arrayContaining([['richRequests', '1'], ['prioritize', '1']]))
  })

  it('serves the key only to a node with Web Push, to a hosted member too, and hands a test what the node holds', async () => {
    const key = new Request('http://mock.local/api/push/vapid')
    expect((await createMockNode().handle(key)).status).toBe(404)
    const node = createMockNode({ webPush: true, guest: { member: 'dave', label: 'Dave' } })
    expect((await node.handle(key)).status).toBe(200)
    expect(node.pushSubscriptions()).toEqual([])
    expect(createMockNode().pushSubscriptions()).toEqual([])
  })

  /** A subscription as a browser sends it, to the feature started for a node that has the options, with the devices the account has as `devices` says. */
  const subscribe = async (options: FeatureOptions, body: Record<string, unknown>, devices: Set<string> = new Set()) => {
    const removed: Array<() => void> = []
    const given: FeatureContext = { ...context, readWrite: async () => ({ body }), deviceIds: () => devices, onDeviceRemoved: (listener) => void removed.push(listener) }
    const node = startFeatures(options, given)
    const request = new Request('http://mock.local/api/push/subscriptions', { method: 'POST' })
    const answer = await node.answer(request, new URL(request.url))
    return { answer, node, removed, devices }
  }
  const input = (extra: Record<string, unknown> = {}) => ({ endpoint: 'https://push.example.com/a', keys: { p256dh: 'k', auth: 'a' }, events: ['request'], ...extra })

  it('takes a registration that names a device only for a node with pushDevice, and only for a device the account has', async () => {
    expect((await subscribe({ webPush: true }, input({ device: 'd-1' }), new Set(['d-1']))).answer?.status).toBe(400)
    expect((await subscribe({ webPush: true, pushDevice: true }, input({ device: 'd-2' }), new Set(['d-1']))).answer?.status).toBe(400)
    expect((await subscribe({ webPush: true, pushDevice: true }, input({ device: 'd-1' }), new Set(['d-1']))).answer?.status).toBe(200)
  })

  it('takes the kind teamNode only for a node with teamNodeNotices', async () => {
    const body = input({ events: ['request', 'teamNode'] })
    expect((await subscribe({ webPush: true }, body)).answer?.status).toBe(400)
    expect((await subscribe({ webPush: true, teamNodeNotices: true }, body)).answer?.status).toBe(200)
  })

  it('takes the kind unit only for a node with unitNotices', async () => {
    const body = input({ events: ['request', 'unit'] })
    expect((await subscribe({ webPush: true, teamNodeNotices: true }, body)).answer?.status).toBe(400)
    expect((await subscribe({ webPush: true, unitNotices: true }, body)).answer?.status).toBe(200)
  })

  it('takes the kind rule only for a node with ruleActions', async () => {
    const body = input({ events: ['request', 'rule'] })
    expect((await subscribe({ webPush: true, unitNotices: true }, body)).answer?.status).toBe(400)
    expect((await subscribe({ webPush: true, ruleActions: true }, body)).answer?.status).toBe(200)
  })

  it('says every registration was refused by its push service when it is asked to, and not otherwise', async () => {
    expect(((await (await subscribe({ webPush: true, webPushFailing: true }, input())).answer?.json()) as { lastFailure?: unknown }).lastFailure).toBeDefined()
    expect(((await (await subscribe({ webPush: true }, input())).answer?.json()) as { lastFailure?: unknown }).lastFailure).toBeUndefined()
  })

  it('drops the registrations that name a device the account no longer has, and keeps the ones that name none, once the node says a device was removed, and only for a node with pushDevice', async () => {
    const withDevice = await subscribe({ webPush: true, pushDevice: true }, input({ device: 'd-1' }), new Set(['d-1']))
    expect((withDevice.node.api as { pushSubscriptions: () => unknown[] }).pushSubscriptions()).toHaveLength(1)
    withDevice.devices.delete('d-1')
    for (const listener of withDevice.removed) listener()
    expect((withDevice.node.api as { pushSubscriptions: () => unknown[] }).pushSubscriptions()).toHaveLength(0)
    const none = await subscribe({ webPush: true, pushDevice: true }, input(), new Set(['d-1']))
    none.devices.delete('d-1')
    for (const listener of none.removed) listener()
    expect((none.node.api as { pushSubscriptions: () => unknown[] }).pushSubscriptions()).toHaveLength(1)
    const without = await subscribe({ webPush: true }, input())
    expect(without.removed).toHaveLength(0)
  })

  it('is asked for by the running node from what it resolved, and by a test as the query says', () => {
    expect(optionsFromQuery(undefined, { ...resolvedOff, webPush: true, webPushFailing: true })).toMatchObject({ webPush: true, webPushFailing: true })
    expect(optionsFromQuery(undefined, resolvedOff)).not.toHaveProperty('webPush')
    expect(optionsFromQuery(new URLSearchParams('pushDevice=1&teamNodeNotices=1&unitNotices=1'), resolvedOff)).toMatchObject({ pushDevice: true, teamNodeNotices: true, unitNotices: true })
    expect(queryOfFeatures({ webPush: true, webPushFailing: true, pushDevice: true })).toEqual(expect.arrayContaining([['webPush', '1'], ['webPushFailing', '1'], ['pushDevice', '1']]))
  })
})

describe('the push tokens of the mock node', () => {
  const TOKEN = 'ab'.repeat(32)
  /** A call to the feature started for a node with these options; `devices` are the ones the account has. */
  const start = (options: FeatureOptions, body: unknown = undefined, devices: Set<string> = new Set()) => {
    const removed: Array<() => void> = []
    const given: FeatureContext = { ...context, readWrite: async () => ({ body }), deviceIds: () => devices, onDeviceRemoved: (listener) => void removed.push(listener) }
    const node = startFeatures(options, given)
    const call = (method: string, path: string, withBody: unknown = body) => {
      given.readWrite = async () => ({ body: withBody })
      return node.answer(new Request(`http://mock.local${path}`, { method }), new URL(`http://mock.local${path}`))
    }
    return { node, call, removed, devices }
  }
  const registration = (extra: Record<string, unknown> = {}) => ({ token: TOKEN, environment: 'production', label: 'Alice’s iPhone', ...extra })

  it('takes a registration that is well formed, keeps one for each token, and lists each by the last 8 characters of its token', async () => {
    const { call, node } = start({})
    expect((await call('POST', '/api/push/tokens', registration()))?.status).toBe(200)
    expect((await call('POST', '/api/push/tokens', registration({ label: 'Renamed' })))?.status).toBe(200)
    expect(((await (await call('GET', '/api/push/tokens'))?.json()) as { tokens: Array<{ token: string; label: string }> }).tokens).toEqual([expect.objectContaining({ token: TOKEN.slice(-8), label: 'Renamed' })])
    expect((node.api as { pushTokens: () => unknown[] }).pushTokens()).toEqual([{ token: TOKEN, environment: 'production', label: 'Renamed' }])
  })

  it('refuses a token that is not hex, an environment it does not know and a label that is empty', async () => {
    const { call } = start({})
    expect((await call('POST', '/api/push/tokens', registration({ token: 'xyz' })))?.status).toBe(400)
    expect((await call('POST', '/api/push/tokens', registration({ environment: 'staging' })))?.status).toBe(400)
    expect((await call('POST', '/api/push/tokens', registration({ label: ' ' })))?.status).toBe(400)
  })

  it('answers the status it is asked to for a registration, as a node that does not take tokens or is failing', async () => {
    expect((await start({ pushTokensFailWith: 404 }).call('POST', '/api/push/tokens', registration()))?.status).toBe(404)
  })

  it('takes a device only for a node with pushDevice and a device the account has, and drops what names a removed one', async () => {
    expect((await start({}, undefined, new Set(['d-1'])).call('POST', '/api/push/tokens', registration({ device: 'd-1' })))?.status).toBe(400)
    expect((await start({ pushDevice: true }, undefined, new Set(['d-1'])).call('POST', '/api/push/tokens', registration({ device: 'd-2' })))?.status).toBe(400)
    const tied = start({ pushDevice: true }, undefined, new Set(['d-1']))
    expect((await tied.call('POST', '/api/push/tokens', registration({ device: 'd-1' })))?.status).toBe(200)
    expect((await tied.call('POST', '/api/push/tokens', registration({ token: 'cd'.repeat(32), label: 'Old iPad' })))?.status).toBe(200)
    tied.devices.delete('d-1')
    for (const listener of tied.removed) listener()
    expect((tied.node.api as { pushTokens: () => Array<{ label: string }> }).pushTokens().map((one) => one.label)).toEqual(['Old iPad'])
    expect(start({}).removed).toHaveLength(0)
  })

  it('removes a token by its id or by the token, and answers 204', async () => {
    const { call, node } = start({})
    await call('POST', '/api/push/tokens', registration())
    const id = ((node.api as { pushTokenEntries: () => Array<{ id: string }> }).pushTokenEntries()[0] as { id: string }).id
    expect((await call('DELETE', `/api/push/tokens/${id}`))?.status).toBe(204)
    expect((node.api as { pushTokens: () => unknown[] }).pushTokens()).toEqual([])
  })
})

/** What one entry in a list is enough for: a feature the mock node has never heard of, added as a single entry to a list of its own. */
describe('a feature that is added as one entry', () => {
  interface LampOptions {
    lamp?: boolean
  }
  let starts = 0
  const lamp: MockFeature<LampOptions, LampOptions> = {
    capability: 'lamp',
    select: (options) => {
      starts += 1
      return options.lamp === true ? (request, url) => (request.method === 'GET' && url.pathname === '/api/lamp' ? json({ on: true }) : undefined) : undefined
    },
    isOwnerRoute: (pathname) => pathname === '/api/lamp',
    fromQuery: (query) => (query?.get('lamp') === '1' ? { lamp: true } : {}),
    toQuery: ({ lamp }) => (lamp === true ? [['lamp', '1']] : []),
  }
  const registry = createRegistry([lamp])

  it('gives its capability, its route, the options a running node reads and a test asks, and its owner route, and nothing else had to be told of it', async () => {
    const on = registry.start({ lamp: true }, context)
    expect(on.capabilities).toEqual(['lamp'])
    expect(await (await on.answer(ask('/api/lamp'), new URL('http://mock.local/api/lamp')))?.json()).toEqual({ on: true })
    expect(await on.answer(ask('/api/other'), new URL('http://mock.local/api/other'))).toBeUndefined()
    const off = registry.start({}, context)
    expect(off.capabilities).toEqual([])
    expect(await off.answer(ask('/api/lamp'), new URL('http://mock.local/api/lamp'))).toBeUndefined()
    expect(registry.optionsFromQuery(new URLSearchParams('lamp=1'), resolvedOff)).toEqual({ lamp: true })
    expect(registry.queryOf({ lamp: true })).toEqual([['lamp', '1']])
    expect(registry.isOwnerRoute('/api/lamp')).toBe(true)
    expect(registry.isOwnerRoute('/api/budget')).toBe(false)
  })

  it('hands a test what it keeps, with its answer, from the same start: what the test reads is what the answer wrote', async () => {
    const counted: MockFeature<object, object, { rings: () => number }> = {
      select: () => {
        let rings = 0
        return {
          answer: (request, url) => {
            if (request.method !== 'POST' || url.pathname !== '/api/bell') return undefined
            rings += 1
            return json({ rings })
          },
          api: { rings: () => rings },
        }
      },
      isOwnerRoute: () => false,
      fromQuery: () => ({}),
      toQuery: () => [],
    }
    const node = createRegistry([lamp, counted]).start({}, context)
    await node.answer(new Request('http://mock.local/api/bell', { method: 'POST' }), new URL('http://mock.local/api/bell'))
    await node.answer(new Request('http://mock.local/api/bell', { method: 'POST' }), new URL('http://mock.local/api/bell'))
    expect((node.api as { rings: () => number }).rings()).toBe(2)
  })

  it('is started once for a node, not for each request, so that it may keep what it needs', async () => {
    starts = 0
    const node = registry.start({ lamp: true }, context)
    for (let request = 0; request < 3; request += 1) await node.answer(ask('/api/lamp'), new URL('http://mock.local/api/lamp'))
    expect(starts).toBe(1)
  })
})

describe('the token use of a team, as the node reads it', () => {
  it('refuses a team whose node has not been reached (503), and one that is not there (404 “No such team.”), before it looks at the route: whether it is on, off or failing', async () => {
    const [org, team] = UNREADABLE_TEAM.split('/')
    for (const [state, options] of [['on', { usage: true }], ['off', {}], ['failing', { usage: true, usageFailsWith: 502 }]] as const) {
      const node = createMockNode({ ...options, moreOrgs: true, now })
      expect((await node.handle(ask(`/api/orgs/${org}/teams/${team}/usage`))).status, `unreadable, ${state}`).toBe(503)
      const missing = await node.handle(ask('/api/orgs/acme/teams/nobody/usage'))
      expect([missing.status, await missing.json()], `not there, ${state}`).toEqual([404, { error: 'No such team.' }])
    }
  })
})

describe('the activity of a team, as the node reads it', () => {
  const since = '2026-11-25T11:00:00Z'

  it('refuses a team whose node has not been reached (503), and one that is not there (404 “No such team.”), before it looks at the route: whether the feed is on, off or failing', async () => {
    const [org, team] = UNREADABLE_TEAM.split('/')
    for (const [state, options] of [['on', { activity: true }], ['off', {}], ['failing', { activity: true, activityFailsWith: 502 }]] as const) {
      const node = createMockNode({ ...options, moreOrgs: true, now })
      expect((await node.handle(ask(`/api/orgs/${org}/teams/${team}/activity?since=${since}`))).status, `unreadable, ${state}`).toBe(503)
      const missing = await node.handle(ask(`/api/orgs/acme/teams/nobody/activity?since=${since}`))
      expect([missing.status, await missing.json()], `not there, ${state}`).toEqual([404, { error: 'No such team.' }])
    }
  })

  it('lets the agents of the org’s other teams write to a team’s, and not its own', async () => {
    const node = createMockNode({ activity: true, activityClock: feedClock, now })
    const viewOf = async (team: string): Promise<TeamView> => ((await (await node.handle(ask(`/api/orgs/acme/teams/${team}/view`))).json()) as { view: TeamView }).view
    const [app, site] = [await viewOf('app'), await viewOf('site')]
    const outsiders = site.people.filter((person) => person.kind === 'agent').map((person) => person.id)
    const answer = await (await node.handle(ask(`/api/orgs/acme/teams/app/activity?since=${since}`))).json()
    expect(outsiders.length).toBeGreaterThan(0)
    expect(answer).toEqual(activityFor(app, Date.parse(since), feedClock(), MAX_EVENTS, outsiders))
  })
})

describe('what a hosted member is refused', () => {
  it('is every route of the owner: the features’ own, the org itself, the evaluation and effort, a team’s usage, the push tokens and the telemetry; and not a team’s view', () => {
    for (const path of ['/api/orgs/acme', '/api/orgs/acme/evaluation', '/api/orgs/acme/effort', '/api/orgs/acme/teams/app/usage', '/api/orgs/acme/outcomes', '/api/orgs/acme/outcomes/readings', '/api/orgs/acme/outcomes/observations', '/api/orgs/acme/teams/app/activity', '/api/push/tokens', '/api/push/tokens/t-1', '/api/telemetry']) {
      expect(isRefusedToGuest(path), path).toBe(true)
    }
    expect(isRefusedToGuest('/api/orgs/acme/teams/app/view')).toBe(false)
  })
})
