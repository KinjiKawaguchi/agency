import { cleanup, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '../api/client'
import { renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'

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

  it('sends the address of the costs page that is gone to the units page, on the Budget tab', async () => {
    const { history } = renderApp({ path: '/costs', node: createTestNode({ chart: 'sample' }), enrolled: true })
    const tree = await screen.findByRole('group', { name: 'Tree of units' })
    expect(history.location.pathname).toBe('/org')
    expect(history.location.search).toBe('?tab=budget')
    expect(tree).toBeInTheDocument()
  })

  it('takes an org the address leaves empty for none named, and draws the account’s first', async () => {
    renderApp({ path: '/org?org=', node: createTestNode({ chart: 'sample' }), enrolled: true })
    expect(await screen.findByRole('group', { name: 'Tree of units' })).toBeInTheDocument()
  })

  it('says the same in Japanese, with the owner’s words', async () => {
    renderApp({ path: '/org', locale: 'ja', node: createTestNode({ chart: 'sample' }), enrolled: true })
    expect(await screen.findByRole('group', { name: '単位の木' })).toBeInTheDocument()
    expect(screen.getByText(/^単位 \d+ つ、メンバー \d+ 人$/)).toBeInTheDocument()
    expect(screen.getByRole('heading', { level: 1, name: '単位' })).toBeInTheDocument()
  })
})

describe('the addresses of the org screen', () => {
  const open = (path: string, options: Parameters<typeof createTestNode>[0] = { chart: 'sample' }) => renderApp({ path, node: createTestNode(options), enrolled: true })

  it('opens the org the address names, and the unit under it, with the unit’s row selected', async () => {
    open('/org/acme/dev')
    expect(await screen.findByRole('heading', { level: 2, name: 'Development' })).toBeInTheDocument()
    expect(within(await screen.findByRole('group', { name: 'Tree of units' })).getByRole('button', { current: true })).toHaveTextContent('Development')
  })

  it.each([
    ['an old address with the org and the unit', '/org?org=acme&unit=dev', '/org/acme/dev', ''],
    ['an old address that names a team, which is the unit of the same id', '/org?org=acme&team=app', '/org/acme/app', ''],
    ['an old address that names no org: the first one’s', '/org?unit=dev', '/org/acme/dev', ''],
    ['an address of the interim page, with its tab', '/units/dev?org=acme&tab=goal', '/org/acme/dev', 'tab=goal'],
    ['an address of the interim page that names no org', '/units/dev', '/org/acme/dev', ''],
    ['an old address of an org only', '/org?org=acme', '/org/acme', ''],
    ['an address of the interim page that opens a person', '/units/dev?org=acme&person=carol', '/org/acme/dev', 'person=carol'],
  ])('sends %s to the page of the unit', async (_name, from, to, search) => {
    const { history } = open(from)
    await screen.findByRole('group', { name: 'Tree of units' })
    await waitFor(() => expect(history.location.pathname).toBe(to))
    expect(history.location.search).not.toContain('unit=')
    expect(history.location.search).not.toContain('team=')
    expect(history.location.search).not.toContain('org=')
    if (search !== '') expect(history.location.search).toContain(search)
  })

  it('takes the unit of the path over the one an old search names, and leaves a search of an org’s page that names a unit alone', async () => {
    const first = open('/org/acme/dev?org=acme&unit=app')
    await screen.findByRole('group', { name: 'Tree of units' })
    await waitFor(() => expect(first.history.location.pathname).toBe('/org/acme/dev'))
    cleanup()
    const second = open('/org/acme?unit=dev')
    await screen.findByRole('group', { name: 'Tree of units' })
    await new Promise((resolve) => setTimeout(resolve, 200))
    expect(second.history.location.pathname).toBe('/org/acme')
  })

  it('has no select of orgs for an account with one, and one, a temporary one, for an account with several', async () => {
    const user = userEvent.setup()
    open('/org/acme')
    await screen.findByRole('group', { name: 'Tree of units' })
    expect(screen.queryByRole('combobox', { name: 'Org' })).not.toBeInTheDocument()
    cleanup()
    const { history } = open('/org/acme', { chart: 'sample', moreOrgs: true })
    const select = await screen.findByRole('combobox', { name: 'Org' })
    expect(select.closest('label')).toHaveTextContent('Org')
    expect(within(select).getAllByRole('option').length).toBeGreaterThan(1)
    expect(select).toHaveValue('acme')
    await user.selectOptions(select, within(select).getAllByRole('option').find((option) => (option as HTMLOptionElement).value !== 'acme') as HTMLElement)
    await waitFor(() => expect(history.location.pathname).not.toBe('/org/acme'))
    expect(history.location.pathname).toMatch(/^\/org\/[^/]+$/)
  })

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
    ['English', 'en', ['Head', 'Also here']],
    ['Japanese', 'ja', ['責任者', '兼務']],
  ] as const)('draws no role or affiliation tag on a row of a person or agent, in %s', async (_name, locale, words) => {
    renderApp({ path: '/org', locale, node: node(), enrolled: true })
    await rowOf('App lead')
    const rows = peopleRows()
    expect(rows.length).toBeGreaterThan(3)
    for (const row of rows) {
      for (const word of words) expect(row).not.toHaveTextContent(word)
      expect(row.querySelector('.unit-tag')).toBeNull()
    }
  })

  it('draws the head of a unit as the first row of the unit, and the one who heads several units as a row like any other in each', async () => {
    renderApp({ path: '/org', node: node(), enrolled: true })
    await rowOf('App lead')
    const firstUnder = (unit: string): string | undefined => peopleRows().find((row) => row.dataset.unit === unit)?.dataset.person
    expect([firstUnder('app'), firstUnder('dev'), firstUnder('product')]).toEqual(['app-lead', 'dev-lead', 'alice'])
    const alice = peopleRows().filter((row) => row.dataset.person === 'alice')
    expect(alice).toHaveLength(2)
    for (const row of alice) expect(row.querySelectorAll('.unit-person > *')).toHaveLength(2)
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
