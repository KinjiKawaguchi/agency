import { cleanup, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import sample from '../../../../../testdata/orgchart.sample.json'

describe('the units page', () => {
  it('draws the tree of the org’s units with their count, and opens the page of one in the address', async () => {
    const user = userEvent.setup()
    const { history } = renderApp({ path: '/org', node: createTestNode({ chart: 'sample' }), enrolled: true })
    const tree = await screen.findByRole('group', { name: 'Tree of units' })
    const first = tree.querySelector('.unit-node') as HTMLElement
    expect(screen.getByText(/^\d+ units?, \d+ participants?$/)).toBeInTheDocument()
    await user.click(first)
    await waitFor(() => expect(history.location.pathname).toMatch(/^\/org\/acme\/[^/]+$/))
    expect(within(tree).getByRole('button', { current: true })).toHaveTextContent(first.textContent ?? '')
  })

  it('counts the seats beside the units and the members, apart from them', async () => {
    renderApp({ path: '/org', node: createTestNode({ chart: 'sample' }), enrolled: true })
    await screen.findByRole('group', { name: 'Tree of units' })
    expect(screen.getByText(`Not joined ${sample.seats.length}`)).toBeInTheDocument()
    expect(screen.getByTitle('Not joined')).toHaveClass('units-seats')
  })

  it('counts no seats where the org has none', async () => {
    const node = createTestNode({ chart: 'sample' })
    const client = createApiClient(async (request) => {
      if (!new URL(request.url, 'http://mock.local').pathname.endsWith('/chart')) return node.handle(request)
      return new Response(JSON.stringify({ ...sample, seats: [] }), { headers: { 'content-type': 'application/json' } })
    })
    renderApp({ path: '/org', node, client, enrolled: true })
    await screen.findByRole('group', { name: 'Tree of units' })
    expect(screen.queryByTitle('Not joined')).toBeNull()
    expect(screen.queryByText(/^Not joined/)).toBeNull()
  })

  it('has the tree in a sidebar: its edge makes it wider, and hidden it stays hidden over a new visit until it is shown again', async () => {
    const user = userEvent.setup()
    const node = createTestNode({ chart: 'sample' })
    renderApp({ path: '/org', node, enrolled: true })
    await screen.findByRole('group', { name: 'Tree of units' })
    const edge = screen.getByRole('separator', { name: 'Width of the tree of units' })
    expect(edge).toHaveAttribute('aria-valuenow', '320')
    edge.focus()
    await user.keyboard('{ArrowRight}')
    await user.click(screen.getByRole('button', { name: 'Hide the tree of units' }))
    expect(screen.queryByRole('group', { name: 'Tree of units' })).toBeNull()
    expect(JSON.parse(window.localStorage.getItem('agency.sidebar.units') ?? '{}')).toEqual({ hidden: true, width: 336 })
    cleanup()
    renderApp({ path: '/org', node, enrolled: true })
    await user.click(await screen.findByRole('button', { name: 'Show the tree of units' }))
    expect(await screen.findByRole('group', { name: 'Tree of units' })).toBeInTheDocument()
    expect(screen.getByRole('separator', { name: 'Width of the tree of units' })).toHaveAttribute('aria-valuenow', '336')
  })

  it('says the same in Japanese, with the owner’s words', async () => {
    renderApp({ path: '/org', locale: 'ja', node: createTestNode({ chart: 'sample' }), enrolled: true })
    expect(await screen.findByRole('group', { name: 'チームの木' })).toBeInTheDocument()
    expect(screen.getByText(/^チーム \d+ つ、メンバー \d+ 人$/)).toBeInTheDocument()
    expect(screen.getByRole('heading', { level: 1, name: 'チーム' })).toBeInTheDocument()
  })
})

describe('the addresses of the org screen', () => {
  const open = (path: string, options: Parameters<typeof createTestNode>[0] = { chart: 'sample' }) => renderApp({ path, node: createTestNode(options), enrolled: true })

  it('opens the org the address names, and the unit under it, with the unit’s row selected', async () => {
    open('/org/acme/dev')
    expect(await screen.findByRole('heading', { level: 2, name: 'Development' })).toBeInTheDocument()
    expect(within(await screen.findByRole('group', { name: 'Tree of units' })).getByRole('button', { current: true })).toHaveTextContent('Development')
  })

  it('has no chips and no org name for an account with one org', async () => {
    open('/org/acme')
    await screen.findByRole('group', { name: 'Tree of units' })
    expect(screen.queryByRole('group', { name: 'Org' })).not.toBeInTheDocument()
    expect(screen.queryByRole('heading', { level: 2, name: 'Acme' })).not.toBeInTheDocument()
  })
})

describe('the org screen of an account that belongs to more than one org', () => {
  const open = (path: string) => renderApp({ path, node: createTestNode({ chart: 'sample', moreOrgs: true }), enrolled: true })
  const chips = () => within(screen.getByRole('group', { name: 'Org' }))
  const orgNames = () => screen.getAllByRole('heading', { level: 2 }).map((heading) => heading.textContent).filter((name) => ['Acme', 'Lab', 'Club'].includes(name ?? ''))
  const treeOf = async (org: string) => within(await screen.findByRole('region', { name: org }))
  const rowOf = async (org: string, name: RegExp) => (await treeOf(org)).findByRole('button', { name })

  beforeEach(() => window.localStorage.clear())

  it('draws one tree for each org by default, each under its org’s name, with no chip pressed and no total across orgs', async () => {
    open('/org')
    expect(await rowOf('Lab', /^Research/)).toBeInTheDocument()
    expect(await rowOf('Club', /^Garden/)).toBeInTheDocument()
    expect(await rowOf('Acme', /^Development$/)).toBeInTheDocument()
    expect(orgNames()).toEqual(['Acme', 'Lab', 'Club'])
    expect(screen.getAllByRole('group', { name: 'Tree of units' })).toHaveLength(3)
    expect(chips().getAllByRole('button').every((chip) => chip.getAttribute('aria-pressed') === 'false')).toBe(true)
    expect(screen.getAllByText(/^\d+ units?, \d+ participants?$/)).toHaveLength(3)
    expect(within(screen.getByRole('region', { name: 'Lab' })).getByText('2 units, 4 participants')).toBeInTheDocument()
  })

  it('narrows the trees to the orgs chosen in the chips, keeps the choice, and draws every org again in one step', async () => {
    const user = userEvent.setup()
    const first = open('/org')
    await rowOf('Club', /^Garden/)
    await user.click(chips().getByRole('button', { name: 'Lab' }))
    await waitFor(() => expect(orgNames()).toEqual(['Lab']))
    await user.click(chips().getByRole('button', { name: 'Club' }))
    await waitFor(() => expect(orgNames()).toEqual(['Lab', 'Club']))
    first.unmount()

    open('/org')
    await rowOf('Lab', /^Research/)
    expect(orgNames()).toEqual(['Lab', 'Club'])
    expect(chips().getByRole('button', { name: 'Lab' })).toHaveAttribute('aria-pressed', 'true')
    await user.click(chips().getByRole('button', { name: 'Lab' }))
    await user.click(chips().getByRole('button', { name: 'Club' }))
    await waitFor(() => expect(orgNames()).toEqual(['Acme', 'Lab', 'Club']))
  })

  it('keeps its choice for this screen: an org chosen on another screen narrows nothing here', async () => {
    window.localStorage.setItem('agency.orgs.chosen.alice.inbox', '["lab"]')
    window.localStorage.setItem('agency.orgs.chosen.alice.talk', '["lab"]')
    open('/org')
    await rowOf('Club', /^Garden/)
    expect(orgNames()).toEqual(['Acme', 'Lab', 'Club'])
    expect(Object.keys(window.localStorage).filter((key) => key.endsWith('.org'))).toEqual([])
  })

  it('opens the page of a unit of the org it is under, and marks only that row in its tree', async () => {
    const user = userEvent.setup()
    const { history } = open('/org')
    await user.click(await rowOf('Lab', /^Research/))
    await waitFor(() => expect(history.location.pathname).toBe('/org/lab/research'))
    expect(await screen.findByRole('heading', { level: 2, name: 'Research' })).toBeInTheDocument()
    expect((await treeOf('Lab')).getByRole('button', { current: true })).toHaveTextContent('Research')
    expect(screen.getAllByRole('button', { current: true })).toHaveLength(1)
    expect(orgNames()).toEqual(['Acme', 'Lab', 'Club'])
  })

  it('marks the open unit, and the open person, only in the tree of the org the address names, though another org has a unit and a member of the same id', async () => {
    const node = createTestNode({ chart: 'sample', moreOrgs: true })
    const client = createApiClient(async (request) => {
      const { pathname } = new URL(request.url, 'http://mock.local')
      if (pathname !== '/api/orgs/lab/chart') return node.handle(request)
      const own = await node.handle(new Request(new URL('/api/orgs/acme/chart', 'http://mock.local'), request))
      return new Response(JSON.stringify({ ...(await own.json()), org: 'lab', label: 'Lab' }), { status: own.status, headers: { 'content-type': 'application/json' } })
    })
    const { history } = renderApp({ path: '/org/lab/dev', node, client, enrolled: true })
    expect(await screen.findByRole('heading', { level: 2, name: 'Development' })).toBeInTheDocument()
    expect(within(await screen.findByRole('region', { name: 'Lab' })).getByRole('button', { current: true })).toHaveTextContent('Development')
    expect(within(await screen.findByRole('region', { name: 'Acme' })).queryByRole('button', { current: true })).not.toBeInTheDocument()
    expect(screen.getAllByRole('button', { current: true })).toHaveLength(1)
    history.push('/org/lab/dev?person=carol')
    await waitFor(() => expect(screen.getAllByRole('button', { current: true })).toHaveLength(1))
    expect(within(screen.getByRole('region', { name: 'Acme' })).queryByRole('button', { current: true })).not.toBeInTheDocument()
  })

  it('keeps the tree of the org whose unit is open though the choice leaves it out', async () => {
    window.localStorage.setItem('agency.orgs.chosen.alice.org', '["club"]')
    open('/org/lab/research')
    expect(await screen.findByRole('heading', { level: 2, name: 'Research' })).toBeInTheDocument()
    expect(orgNames()).toEqual(['Lab', 'Club'])
    expect((await treeOf('Lab')).getByRole('button', { current: true })).toHaveTextContent('Research')
  })

  it('shows the failure of an org whose chart is refused where its tree would be, and the trees of the others', async () => {
    const node = createTestNode({ chart: 'sample', moreOrgs: true })
    const client = createApiClient(async (request) => (new URL(request.url, 'http://mock.local').pathname === '/api/orgs/lab/chart' ? new Response(JSON.stringify({ error: 'Not for this account.' }), { status: 403, headers: { 'content-type': 'application/json' } }) : node.handle(request)))
    renderApp({ path: '/org', node, client, enrolled: true })
    expect(await within(await screen.findByRole('region', { name: 'Lab' })).findByRole('button', { name: 'Try again' })).toBeInTheDocument()
    expect(await rowOf('Club', /^Garden/)).toBeInTheDocument()
    expect(await rowOf('Acme', /^Development$/)).toBeInTheDocument()
  })
})

describe('the org screen, more addresses', () => {
  const open = (path: string, options: Parameters<typeof createTestNode>[0] = { chart: 'sample' }) => renderApp({ path, node: createTestNode(options), enrolled: true })

  it('says in the tree’s place that the node is too old, when it does not list the org chart, and reads no chart', async () => {
    const node = createTestNode({})
    const asked: string[] = []
    const client = createApiClient(async (request) => {
      asked.push(new URL(request.url, 'http://mock.local').pathname)
      return node.handle(request)
    })
    renderApp({ path: '/org', node, client, enrolled: true })
    expect(await screen.findByText('The home node looks too old')).toBeInTheDocument()
    expect(screen.getByText('It cannot give the org screen. Update the node, and it will show.')).toBeInTheDocument()
    expect(asked.some((path) => path.endsWith('/chart'))).toBe(false)
  })

  it.each(['shape1', 'shape3', 'noShape'] as const)('draws the tree of an org whose chart says %s as the node gives it: its departments and teams are units', async (chart) => {
    open('/org/acme', { chart })
    const tree = await screen.findByRole('group', { name: 'Tree of units' })
    expect(within(tree).getAllByRole('button').length).toBeGreaterThan(0)
    expect(screen.queryByText('The home node looks too old')).not.toBeInTheDocument()
  })

  it('says it in Japanese', async () => {
    renderApp({ path: '/org', locale: 'ja', node: createTestNode({}), enrolled: true })
    expect(await screen.findByText('ホームノードが古いようです')).toBeInTheDocument()
  })

  it('is a failed read where the tree would be, not the old node’s sentence, when the chart is refused', async () => {
    const node = createTestNode({ chart: 'sample' })
    const client = createApiClient(async (request) => (new URL(request.url, 'http://mock.local').pathname.endsWith('/chart') ? new Response(JSON.stringify({ error: 'Not for this account.' }), { status: 403, headers: { 'content-type': 'application/json' } }) : node.handle(request)))
    renderApp({ path: '/org', node, client, enrolled: true })
    expect(await screen.findByRole('button', { name: 'Try again' })).toBeInTheDocument()
    expect(screen.queryByText('The home node looks too old')).not.toBeInTheDocument()
  })
})

describe('the people and agents under the units', () => {
  const agentEntry = { org: 'acme', team: 'app', teamLabel: 'app', talkWith: 'lead', label: 'App lead', orgAgent: 'app-lead', isAwaitingReply: false }
  const node = () => createTestNode({ chart: 'sample', conversations: true, conversationAnswers: { list: { agents: [agentEntry], unavailable: [] } } })
  const rowOf = async (label: string): Promise<HTMLElement> => (await screen.findAllByText(label))[0]?.closest('[data-person]') as HTMLElement

  it('draws each under its unit and offers talk only on the agent the node lists', async () => {
    renderApp({ path: '/org', node: node(), enrolled: true })
    const lead = await rowOf('App lead')
    expect(await within(lead).findByRole('link', { name: 'Talk to App lead' })).toHaveAttribute('href', '/talk/acme/app/lead')
    expect(within(await rowOf('Carol')).queryByRole('link')).not.toBeInTheDocument()
    expect(within(await rowOf('Development lead')).queryByRole('link')).not.toBeInTheDocument()
  })

  const peopleRows = (): HTMLElement[] => [...document.querySelectorAll<HTMLElement>('[data-person]')]

  it.each([
    ['English', 'en', 'Head', 'Also'],
    ['Japanese', 'ja', '責任者', '兼務'],
  ] as const)('says on the row of a head that they are one, and on their other place that they hold it too, in %s', async (_name, locale, head, also) => {
    renderApp({ path: '/org', locale, node: node(), enrolled: true })
    await rowOf('App lead')
    const badges = peopleRows().flatMap((row) => [...row.querySelectorAll('.unit-badge')].map((badge) => `${row.dataset.unit}/${row.dataset.person}: ${badge.textContent}`))
    expect([...badges].sort()).toEqual([`/alice: ${also}`, `app/app-lead: ${head}`, `dev/dev-lead: ${head}`, `product/alice: ${head}`, `web/dev-lead: ${also}`].sort())
  })

  it('draws the head of a unit as the first row of the unit, and the one who heads several units in each', async () => {
    renderApp({ path: '/org', node: node(), enrolled: true })
    await rowOf('App lead')
    const firstUnder = (unit: string): string | undefined => peopleRows().find((row) => row.dataset.unit === unit)?.dataset.person
    expect([firstUnder('app'), firstUnder('dev'), firstUnder('product')]).toEqual(['app-lead', 'dev-lead', 'alice'])
    const alice = peopleRows().filter((row) => row.dataset.person === 'alice')
    expect(alice).toHaveLength(2)
  })

  it('asks no list of conversations of a node that does not offer them, and shows no talk', async () => {
    renderApp({ path: '/org', node: createTestNode({ chart: 'sample' }), enrolled: true })
    expect(within(await rowOf('App lead')).queryByRole('link')).not.toBeInTheDocument()
  })
})

describe('the state of the agents under the units', () => {
  const isView = (request: Request): boolean => new URL(request.url, 'http://mock.local').pathname === '/api/orgs/acme/teams/app/view'
  /** The node, with `agentParties` put in the answer of the app team's view as the home node would give it. */
  const nodeWith = (parties: readonly object[] | undefined) => {
    const node = createTestNode({ chart: 'sample' })
    const client = createApiClient(async (request) => {
      const answer = await node.handle(request)
      if (!isView(request) || parties === undefined) return answer
      return new Response(JSON.stringify({ ...(await answer.json()), agentParties: parties }), { status: answer.status, headers: { 'content-type': 'application/json' } })
    })
    return { node, client }
  }
  const rowOf = async (label: string): Promise<HTMLElement> => (await screen.findAllByText(label))[0]?.closest('.unit-person') as HTMLElement

  it('puts the state of the participant the node says is the agent on its row, and none on an agent the node names no participant for', async () => {
    const { node, client } = nodeWith([{ name: 'lead', id: 'app-lead' }, { name: 'frontend', id: 'dev-lead' }])
    renderApp({ path: '/org', node, client, enrolled: true })
    expect(await within(await rowOf('App lead')).findByRole('img', { name: 'Working' })).toBeInTheDocument()
    expect(await within(await rowOf('Development lead')).findByRole('img', { name: 'Idle' })).toBeInTheDocument()
    expect(within(await rowOf('Carol')).queryByRole('img')).not.toBeInTheDocument()
  })

  it('takes the state from the teams of this org only, though another org’s team names the same agent id', async () => {
    const node = createTestNode({ chart: 'sample', moreOrgs: true })
    const client = createApiClient(async (request) => {
      const answer = await node.handle(request)
      const { pathname } = new URL(request.url, 'http://mock.local')
      if (!/^\/api\/orgs\/[^/]+\/teams\/[^/]+\/view$/.test(pathname)) return answer
      const snapshot = await answer.json()
      if (pathname.startsWith('/api/orgs/acme/')) return new Response(JSON.stringify(pathname.endsWith('/app/view') ? { ...snapshot, agentParties: [{ name: 'lead', id: 'app-lead' }] } : snapshot), { status: answer.status, headers: { 'content-type': 'application/json' } })
      // Another org's team has a participant that is "app-lead" of its own org, and is not running.
      const person = snapshot.view.people[0]
      const view = { ...snapshot.view, people: [{ ...person, state: 'away' }, ...snapshot.view.people.slice(1)] }
      return new Response(JSON.stringify({ ...snapshot, view, agentParties: [{ name: person.id, id: 'app-lead' }] }), { status: answer.status, headers: { 'content-type': 'application/json' } })
    })
    renderApp({ path: '/org', node, client, enrolled: true })
    expect(await within(await rowOf('App lead')).findByRole('img', { name: 'Working' })).toBeInTheDocument()
    // Let every team be read before saying it stayed so.
    await new Promise((resolve) => setTimeout(resolve, 300))
    expect(within(await rowOf('App lead')).getByRole('img', { name: 'Working' })).toBeInTheDocument()
  })

  it('draws no state when the node gave no join, however the labels read', async () => {
    const { node, client } = nodeWith(undefined)
    renderApp({ path: '/org', node, client, enrolled: true })
    const row = await rowOf('App lead')
    await waitFor(() => expect(row.querySelector('.is-loading')).toBeNull())
    expect(within(row).queryByRole('img')).not.toBeInTheDocument()
  })
})

describe('the page of a seat', () => {
  it('opens from the tree, says that no one has joined and where it is, and goes to the unit', async () => {
    const user = userEvent.setup()
    const { history } = renderApp({ path: '/org', node: createTestNode({ chart: 'sample' }), enrolled: true })
    await user.click(await screen.findByRole('button', { name: 'Frank, not joined' }))
    expect(await screen.findByRole('heading', { level: 2, name: 'Frank' })).toBeInTheDocument()
    expect(history.location.pathname).toBe('/org/acme/app')
    expect(history.location.search).toContain('seat=frank')
    expect(screen.getByText('No one has joined here yet.')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Frank, not joined' })).toHaveAttribute('aria-current', 'true')
    await user.click(within(screen.getByRole('region', { name: 'Where they are' })).getByRole('link', { name: 'App' }))
    expect(await screen.findByRole('heading', { level: 2, name: 'App' })).toBeInTheDocument()
    expect(history.location.search).not.toContain('seat=')
  })

  it('says of a seat placed in no unit that it is in none', async () => {
    renderApp({ path: '/org/acme?seat=grace', node: createTestNode({ chart: 'sample' }), enrolled: true })
    expect(await screen.findByRole('heading', { level: 2, name: 'Grace' })).toBeInTheDocument()
    expect(screen.getByText('It is in no unit.')).toBeInTheDocument()
  })

  it('says so when the org has no such seat', async () => {
    renderApp({ path: '/org/acme?seat=nobody', node: createTestNode({ chart: 'sample' }), enrolled: true })
    expect(await screen.findByText('No such seat')).toBeInTheDocument()
  })
})

describe('a part of the chart page over the whole window', () => {
  const whole = (): string | undefined => document.documentElement.dataset.whole
  const open = async (path: string) => {
    const page = renderApp({ path, node: createTestNode({ chart: 'sample' }), enrolled: true })
    await screen.findByRole('group', { name: 'Tree of units' })
    return page
  }

  it('is the tree, which gives the window back at its button and at Escape', async () => {
    const user = userEvent.setup()
    await open('/org')
    expect(screen.queryByRole('button', { name: 'Show this page in full screen' })).toBeNull()
    await user.click(screen.getByRole('button', { name: 'Show the org chart in full screen' }))
    expect(whole()).toBe('list')
    await user.click(screen.getByRole('button', { name: 'Leave full screen' }))
    expect(whole()).toBeUndefined()
    await user.click(screen.getByRole('button', { name: 'Show the org chart in full screen' }))
    await user.keyboard('{Escape}')
    expect(whole()).toBeUndefined()
  })

  it('is no longer the tree once something is opened from it', async () => {
    const user = userEvent.setup()
    await open('/org')
    await user.click(screen.getByRole('button', { name: 'Show the org chart in full screen' }))
    await user.click(screen.getByRole('button', { name: /^App$/ }))
    expect(await screen.findByRole('heading', { level: 2, name: 'App' })).toBeInTheDocument()
    expect(whole()).toBeUndefined()
  })

  it('is the open page, until that is closed or the screen is left', async () => {
    const user = userEvent.setup()
    const { unmount } = await open('/org/acme/dev')
    await user.click(await screen.findByRole('button', { name: 'Show this page in full screen' }))
    expect(whole()).toBe('page')
    await user.click(await screen.findByRole('link', { name: 'Units' }))
    await waitFor(() => expect(whole()).toBeUndefined())
    await user.click(screen.getByRole('button', { name: 'Show the org chart in full screen' }))
    expect(whole()).toBe('list')
    unmount()
    expect(whole()).toBeUndefined()
  })

  it('can be left while the page is read, and where the page cannot be read', async () => {
    const user = userEvent.setup()
    const node = createTestNode({ chart: 'sample' })
    const client = createApiClient(async (request) => {
      if (!new URL(request.url, 'http://mock.local').pathname.endsWith('/chart')) return node.handle(request)
      return new Response(JSON.stringify({ error: 'The node is unavailable.' }), { status: 503, headers: { 'content-type': 'application/json' } })
    })
    renderApp({ path: '/org/acme/dev', node, client, enrolled: true })
    const button = await screen.findByRole('button', { name: 'Show this page in full screen' })
    expect(screen.queryByRole('heading', { level: 2, name: 'Development' })).toBeNull()
    await user.click(button)
    expect(whole()).toBe('page')
    await waitFor(() => expect(document.querySelector('.units-detail [role="alert"]')).not.toBeNull())
    // The same button through it all, so that the keyboard stays on it.
    expect(screen.getByRole('button', { name: 'Leave full screen' })).toBe(button)
    await user.click(button)
    expect(whole()).toBeUndefined()
  })

  it('keeps the window at an Escape that empties the search', async () => {
    const user = userEvent.setup()
    await open('/org')
    await user.click(screen.getByRole('button', { name: 'Show the org chart in full screen' }))
    await user.type(screen.getByRole('searchbox'), 'app')
    await user.keyboard('{Escape}')
    expect(whole()).toBe('list')
  })
})
