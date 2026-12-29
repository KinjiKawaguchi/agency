import { screen, waitFor, within } from '@testing-library/react'
import { createApiClient } from '@/api/client'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmUnitPages } from '@/test/warmPages'

beforeAll(() => warmUnitPages())

/** The tasks a person holds, once drawn: the first region of that name may be the stand-in for code still loading, which another element takes the place of. */
async function drawnHeldTasks(name: string): Promise<HTMLElement> {
  await waitFor(() => expect(screen.getByRole('region', { name }).querySelector('[aria-busy="true"]')).toBeNull())
  return screen.getByRole('region', { name })
}

const pathOf = (request: Request): string => new URL(request.url, 'http://mock.local').pathname
const json = (body: unknown, status = 200): Response => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })

/** Dana: a person of the app unit, whose team's view names her `owner` and says what she is doing, as the home node would put it in the answer (`personParties`). */
const DANA = { id: 'dana', label: 'Dana', kind: 'person', unit: 'app', heads: [], team: 'app' }

interface Options {
  /** The node answers the app team's view with this status. */
  viewFails?: number
  /** The app team's view names Dana (`personParties`). */
  names?: boolean
  /** The state the app team's view gives its `owner`. */
  state?: 'working' | 'idle' | 'unknown'
  /** A unit of no team of its own under the app unit, which Dana sits in. */
  danaInDocs?: boolean
  /** An agent in the Studio unit, which no team runs. */
  botInStudio?: boolean
  /** The team's viewer is a participant the view does not carry, so no team gives the viewer a name. */
  viewerUnnamed?: boolean
}

function open(path: string, locale: 'en' | 'ja', { viewFails, names = true, state = 'working', danaInDocs = false, viewerUnnamed = false, botInStudio = false }: Options = {}) {
  const node = createTestNode({ chart: 'sample', activity: true, conversations: true, tickets: true })
  const client = createApiClient(async (request) => {
    const path = pathOf(request)
    if (path === '/api/orgs/acme/teams/app/view' && viewFails !== undefined) return json({ error: 'The runtime of the team is restarting.' }, viewFails)
    const answer = await node.handle(request)
    if (path === '/api/orgs/acme/chart') {
      const chart = (await answer.json()) as { members: object[]; units: object[] }
      const docs = { id: 'app-docs', label: 'App docs', parent: 'app', holds: { people: 1, agents: 0 }, waiting: 0 }
      return json({ ...chart, ...(danaInDocs ? { units: [...chart.units, docs] } : {}), members: [...chart.members, danaInDocs ? { ...DANA, unit: 'app-docs' } : DANA, ...(botInStudio ? [{ id: 'studio-bot', label: 'Studio bot', kind: 'agent', unit: 'studio', heads: [] }] : [])] })
    }
    if (path === '/api/orgs/acme/teams/app/view' && !viewerUnnamed) {
      const snapshot = (await answer.json()) as { view: { people: Array<{ id: string }> } }
      const people = snapshot.view.people.map((person) => (person.id === 'owner' ? { ...person, state, since: '2026-11-24T11:40:00Z', status: 'Reviewing the plan' } : person))
      return json({ ...snapshot, view: { ...snapshot.view, people }, agentParties: [{ name: 'lead', id: 'app-lead' }], ...(names ? { personParties: [{ name: 'owner', id: 'dana' }] } : {}) })
    }
    if (viewerUnnamed && /^\/api\/orgs\/acme\/teams\/[^/]+\/view$/.test(path)) {
      const snapshot = (await answer.json()) as { view: { people: Array<{ id: string }> } }
      return json({ ...snapshot, view: { ...snapshot.view, people: snapshot.view.people.filter((person) => person.id !== 'owner') } })
    }
    return answer
  })
  return renderApp({ path, locale, node, client, enrolled: true, retryDelays: [0] })
}

describe('the state of a person on their page', () => {
  it('is the state the team gives the participant the node says is the person, with since and the runtime’s line, in English', async () => {
    open('/org/acme/app?person=dana', 'en')
    await screen.findByRole('heading', { level: 2, name: /Dana/ })
    const head = document.querySelector('.unit-head') as HTMLElement
    await waitFor(() => expect(head.textContent).toMatch(/Person · Working/))
    expect(within(screen.getByRole('region', { name: 'What they are doing now' })).getByText('Reviewing the plan')).toBeInTheDocument()
  })

  it('is told in Japanese with the owner’s words', async () => {
    open('/org/acme/app?person=dana', 'ja')
    await screen.findByRole('heading', { level: 2, name: /Dana/ })
    const head = document.querySelector('.unit-head') as HTMLElement
    await waitFor(() => expect(head.textContent).toMatch(/人 · 作業中/))
    expect(within(screen.getByRole('region', { name: 'いまやっていること' })).getByText('Reviewing the plan')).toBeInTheDocument()
  })

  it('is not drawn for a person the node does not name, and the page says a member’s state is shown only when the team’s runtime gives it', async () => {
    open('/org/acme/app?person=dana', 'en', { names: false })
    expect(await screen.findByText('A member’s state is shown only when the team’s runtime gives it.')).toBeInTheDocument()
    expect(document.querySelector('.unit-head')?.textContent).not.toMatch(/Working|Idle|Not running/)
    expect(screen.queryByText('Recent activity')).not.toBeInTheDocument()
  })

  it('is not drawn when the team does not know it: unknown is never idle', async () => {
    open('/org/acme/app?person=dana', 'en', { state: 'unknown' })
    await screen.findByText('Reviewing the plan')
    expect(document.querySelector('.unit-head')?.textContent).not.toMatch(/Working|Idle|Not running/)
  })

  it('says in Japanese that a member’s state is shown only when the runtime gives it', async () => {
    open('/org/acme/product?person=alice', 'ja')
    expect(await screen.findByText('メンバーの状態は、チームのランタイムが返すときだけ出ます。')).toBeInTheDocument()
  })

  it.each([[503], [404]])('says the team could not be read, in our words, when its view fails with %i: not that the team does not report it', async (viewFails) => {
    open('/org/acme/app?person=dana', 'en', { viewFails })
    expect(await screen.findByText('The team could not be read, so the state is not known.')).toBeInTheDocument()
    expect(screen.queryByText('A member’s state is shown only when the team’s runtime gives it.')).not.toBeInTheDocument()
    expect(document.body).not.toHaveTextContent('The runtime of the team is restarting.')
  })

  it.each([
    ['en', 'App could not be read, so what they hold there is not known.'],
    ['ja', 'App を読めませんでした。そこで抱えているものは分かりません。'],
  ] as const)('says in %s that what they hold in a team that could not be read is not known, and not that it cannot be read yet', async (locale, sentence) => {
    open('/org/acme/app?person=dana', locale, { viewFails: 503 })
    const heading = locale === 'en' ? 'Tasks they hold' : '抱えているタスク'
    await waitFor(() => expect(screen.getByRole('region', { name: heading })).toHaveTextContent(sentence))
    expect(screen.getByRole('region', { name: heading }).textContent).not.toMatch(/yet|まだ読めません/)
  })

  it('says it in Japanese for an agent whose team could not be read, and not that the team does not report its state', async () => {
    open('/org/acme/app?person=app-lead', 'ja', { viewFails: 503 })
    expect(await screen.findByText('チームを読めませんでした。状態は分かりません。')).toBeInTheDocument()
    expect(screen.queryByText('チームは、状態を知らせていません。')).not.toBeInTheDocument()
  })

  it('draws a bar in the head while the team is read, and none of the sentences', async () => {
    const node = createTestNode({ chart: 'sample', activity: true, conversations: true })
    const client = createApiClient(async (request) => {
      const path = pathOf(request)
      if (/\/teams\/[^/]+\/view$/.test(path)) return new Promise<Response>(() => undefined)
      const answer = await node.handle(request)
      if (path !== '/api/orgs/acme/chart') return answer
      const chart = (await answer.json()) as { members: object[] }
      return json({ ...chart, members: [...chart.members, DANA] })
    })
    renderApp({ path: '/org/acme/app?person=dana', node, client, enrolled: true })
    await screen.findByRole('heading', { level: 2, name: /Dana/ })
    await waitFor(() => expect(document.querySelector('.unit-head .skeleton')).not.toBeNull())
    expect(screen.queryByText(/could not be read/)).not.toBeInTheDocument()
    expect(screen.queryByText('A member’s state is shown only when the team’s runtime gives it.')).not.toBeInTheDocument()
  })
})

describe('the recent activity and the tasks held of a person', () => {
  it('are drawn for a person the node names, as for an agent, with the live mark', async () => {
    open('/org/acme/app?person=dana', 'en')
    expect(await screen.findByText('Recent activity')).toBeInTheDocument()
    expect(document.querySelector('.person-now .person-live')).not.toBeNull()
    expect(await drawnHeldTasks('Tasks they hold')).toBeInTheDocument()
  })

  it('are those of the team above a person who sits in a unit of no team of its own', async () => {
    open('/org/acme/app-docs?person=dana', 'en', { danaInDocs: true })
    expect(await screen.findByText('Recent activity')).toBeInTheDocument()
    expect(screen.queryByText('No team under their unit reports activity.')).not.toBeInTheDocument()
  })

  it('are not drawn for a person in no team', async () => {
    open('/org/acme/product?person=alice', 'en')
    await screen.findByText('A member’s state is shown only when the team’s runtime gives it.')
    expect(screen.queryByText('Recent activity')).not.toBeInTheDocument()
    expect(document.querySelector('.person-now .person-live')).toBeNull()
    expect(screen.queryByRole('region', { name: 'Tasks they hold' })).not.toBeInTheDocument()
  })
})

describe('the recent activity of a member', () => {
  it('says no team reports it only when the unit has no team at all', async () => {
    open('/org/acme/studio?person=studio-bot', 'en', { botInStudio: true })
    expect(await screen.findByText('No team under their unit reports activity.')).toBeInTheDocument()
  })

  it('is read from the teams that give a person their state, also when their unit has no team of its own', async () => {
    open('/org/acme/studio?person=bob', 'en', { names: false })
    await waitFor(() => expect(document.querySelector('.unit-head')?.textContent).toMatch(/Person · Working/))
    await screen.findByText('Recent activity')
    expect(screen.queryByText('No team under their unit reports activity.')).not.toBeInTheDocument()
  })
})

describe('the heading of what a member is doing', () => {
  it('is, on the viewer’s own page in English, what they are doing now in the second person, and the same words as before in Japanese', async () => {
    const { unmount } = open('/org/acme/studio?person=bob', 'en')
    expect(await screen.findByRole('region', { name: 'What you are doing now' })).toBeInTheDocument()
    expect(screen.queryByText('What they are doing now')).not.toBeInTheDocument()
    unmount()
    open('/org/acme/studio?person=bob', 'ja')
    expect(await screen.findByRole('region', { name: 'いまやっていること' })).toBeInTheDocument()
  })

  it('stays the third person on another member’s page', async () => {
    open('/org/acme/app?person=dana', 'en')
    expect(await screen.findByRole('region', { name: 'What they are doing now' })).toBeInTheDocument()
  })
})

describe('the page of the viewer', () => {
  it('has both what waits for them and, as every member’s page does, what they are doing now: the team’s own name for them gives the state', async () => {
    open('/org/acme/studio?person=bob', 'en', { names: false })
    const doing = await screen.findByRole('region', { name: 'What you are doing now' })
    expect(await screen.findByRole('region', { name: 'Requests for you' })).toBeInTheDocument()
    await waitFor(() => expect(document.querySelector('.unit-head')?.textContent).toMatch(/Person · Working/))
    expect(doing.querySelector('.person-live')).not.toBeNull()
    expect(await drawnHeldTasks('Tasks they hold')).toBeInTheDocument()
  })

  it('draws a bar in the head while the teams are read, as for a member of a team', async () => {
    const node = createTestNode({ chart: 'sample', activity: true, conversations: true })
    const client = createApiClient((request) => (/\/teams\/[^/]+\/view$/.test(pathOf(request)) ? new Promise<Response>(() => undefined) : node.handle(request)))
    renderApp({ path: '/org/acme/studio?person=bob', node, client, enrolled: true })
    await screen.findByRole('heading', { level: 2, name: /Bob/ })
    await waitFor(() => expect(document.querySelector('.unit-head .skeleton')).not.toBeNull())
  })

  it('says a member’s state is shown only when the runtime gives it when no team does, in both languages', async () => {
    const { unmount } = open('/org/acme/studio?person=bob', 'en', { viewerUnnamed: true })
    expect(await screen.findByText('A member’s state is shown only when the team’s runtime gives it.')).toBeInTheDocument()
    unmount()
    open('/org/acme/studio?person=bob', 'ja', { viewerUnnamed: true })
    expect(await screen.findByText('メンバーの状態は、チームのランタイムが返すときだけ出ます。')).toBeInTheDocument()
  })
})

describe('the permissions on a page', () => {
  const items = async (): Promise<string[]> => {
    const section = await screen.findByRole('region', { name: /^(Permissions|権限)$/ })
    return within(section).getAllByRole('listitem').map((item) => item.textContent ?? '')
  }

  it('are, for an agent, what it decides, signs and reads, in English', async () => {
    open('/org/acme/app?person=app-lead', 'en')
    expect(await items()).toEqual(['Decides: None', 'Signs: None (it holds no key)', 'Reads: Its own team'])
  })

  it('are, for an agent, in the owner’s Japanese words', async () => {
    open('/org/acme/app?person=app-lead', 'ja')
    expect(await items()).toEqual(['決める: なし', '署名: なし（鍵を持たない）', '読める: 自分のチーム'])
  })

  it('are, for a person, only what they decide, until the node says their role', async () => {
    open('/org/acme/app?person=dana', 'en')
    expect(await items()).toEqual(['Decides: Requests addressed to them'])
    expect(screen.queryByText(/^Role/)).not.toBeInTheDocument()
    expect(screen.queryByText(/^Reads/)).not.toBeInTheDocument()
  })

  it('include the org changes of the root key on the viewer’s own page, on the node that holds the root, in both languages', async () => {
    const { unmount } = open('/org/acme/studio?person=bob', 'en')
    expect(await items()).toEqual(['Decides: Requests addressed to them', 'Org changes: The root key (this node)'])
    unmount()
    open('/org/acme/studio?person=bob', 'ja')
    expect(await items()).toEqual(['決める: 自分宛てのリクエスト', '組織の変更: 組織の鍵（このノード）'])
  })

  it('leave the org changes out of another person’s page on the same node', async () => {
    open('/org/acme/product?person=alice', 'en')
    expect(await items()).toEqual(['Decides: Requests addressed to them'])
  })
})

describe('what the review of #1961 adds', () => {
  const HUMAN = 'A member’s state is shown only when the team’s runtime gives it.'

  it('leaves the org changes out of the viewer’s own page when the node holds the root of another org, not of this one', async () => {
    const node = createTestNode({ chart: 'sample', activity: true, conversations: true, tickets: true })
    const client = createApiClient(async (request) => {
      const answer = await node.handle(request)
      if (pathOf(request) !== '/api/me') return answer
      const me = (await answer.json()) as { orgs: Array<{ id: string; isRoot: boolean }> }
      const orgs = [...me.orgs.map((org) => ({ ...org, isRoot: false })), { id: 'globex', label: 'Globex', isRoot: true, teams: [] }]
      return json({ ...me, orgs })
    })
    renderApp({ path: '/org/acme/studio?person=bob', locale: 'en', node, client, enrolled: true, retryDelays: [0] })
    const section = await screen.findByRole('region', { name: 'Permissions' })
    expect(within(section).getAllByRole('listitem').map((item) => item.textContent)).toEqual(['Decides: Requests addressed to them'])
  })

  it('does not say a member’s state is shown only when the runtime gives it on the viewer’s page, where a team gives the state', async () => {
    open('/org/acme/studio?person=bob', 'en', { names: false })
    await screen.findByRole('region', { name: 'Requests for you' })
    await waitFor(() => expect(document.querySelector('.unit-head')?.textContent).toMatch(/Person · Working/))
    expect(screen.queryByText(HUMAN)).not.toBeInTheDocument()
  })

  it('draws no bar for a person in no team while the teams are read, and says at once that the runtime gives no state', async () => {
    const node = createTestNode({ chart: 'sample', activity: true, conversations: true })
    const client = createApiClient(async (request) => (/\/teams\/[^/]+\/view$/.test(pathOf(request)) ? new Promise<Response>(() => undefined) : node.handle(request)))
    renderApp({ path: '/org/acme/product?person=alice', node, client, enrolled: true })
    expect(await screen.findByText(HUMAN)).toBeInTheDocument()
    expect(document.querySelector('.unit-head .skeleton')).toBeNull()
  })

  it('finds the tasks a person holds by the names the node gives them, and does not say no team names them', async () => {
    open('/org/acme/app?person=dana', 'en')
    const held = await drawnHeldTasks('Tasks they hold')
    // The sample's tickets give the participant `owner` none, so the whole answer is that Dana holds nothing; without her names it would be that no team names her.
    expect(await within(held).findByText('No tasks in progress, waiting for release or next.')).toBeInTheDocument()
    expect(within(held).queryByText('Their tasks cannot be found, because no team names them.')).not.toBeInTheDocument()
  })

  it.each([
    ['ja', 'app-lead', '抱えているタスク', 'どのチームにもこのエージェントの名前がないため、タスクを探せません。'],
    ['ja', 'dana', '抱えているタスク', 'どのチームにもこのメンバーの名前がないため、タスクを探せません。'],
  ] as const)('says in %s, of a member no team names, that their tasks cannot be found, with the word for what they are (%s)', async (locale, member, region, sentence) => {
    open(`/org/acme/${member === 'dana' ? 'app' : 'dev'}?person=${member === 'dana' ? 'dana' : 'dev-lead'}`, locale, { names: false })
    const held = await drawnHeldTasks(region)
    await waitFor(() => expect(within(held).getByText(/タスクを探せません/)).toBeInTheDocument())
    expect(within(held).getByText(/タスクを探せません/).textContent).toBe(sentence)
  })

  it('says in English, of a person no team names, that no team names them', async () => {
    open('/org/acme/app?person=dana', 'en', { names: false })
    const held = await drawnHeldTasks('Tasks they hold')
    await waitFor(() => expect(held).toHaveTextContent('Their tasks cannot be found, because no team names them.'))
  })
})

describe('the recent activity of a team that does not report it', () => {
  /** The agent `app-lead`'s page: the teams under the app unit are `app` and `app-ios`, and the node answers 404 for the activity of `app-ios` (it reports none). */
  const openLead = (activity: 'answers' | 'fails') => {
    const node = createTestNode({ chart: 'sample', activity: true, conversations: true, tickets: true })
    const client = createApiClient(async (request) => {
      if (activity === 'fails' && pathOf(request) === '/api/orgs/acme/teams/app/activity') return json({ error: 'The runtime of the team is restarting.' }, 503)
      const answer = await node.handle(request)
      if (pathOf(request) !== '/api/orgs/acme/teams/app/view') return answer
      return json({ ...(await answer.json()), agentParties: [{ name: 'lead', id: 'app-lead' }] })
    })
    return renderApp({ path: '/org/acme/app?person=app-lead', locale: 'en', node, client, enrolled: true, retryDelays: [0] })
  }

  it('does not say a team could not be read when its node answered that it reports no activity (404)', async () => {
    openLead('answers')
    const now = await screen.findByRole('region', { name: 'What they are doing now' })
    // The page has read both teams once: the agent's events of `app` are listed.
    await waitFor(() => expect(now.querySelectorAll('.person-event').length).toBeGreaterThan(0))
    await new Promise((resolve) => setTimeout(resolve, 300))
    expect(within(now).queryByText(/could not be read/)).not.toBeInTheDocument()
  })

  it('says a team could not be read when its read failed', async () => {
    openLead('fails')
    const now = await screen.findByRole('region', { name: 'What they are doing now' })
    // Only the team whose read failed is named: `app-ios` answered that it reports no activity.
    expect(await within(now).findByText('App could not be read, so what they did lately is not known.')).toBeInTheDocument()
  })
})
