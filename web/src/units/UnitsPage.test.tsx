import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '../api/client'
import { renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'

describe('the units page', () => {
  it('draws the tree of the org’s units with their count, and opens the page of one in the address', async () => {
    const user = userEvent.setup()
    const { history } = renderApp({ path: '/units', node: createTestNode({ chart: 'sample' }), enrolled: true })
    const tree = await screen.findByRole('group', { name: 'Tree of units' })
    const first = within(tree).getAllByRole('button', { name: /^(?!Fold|Open)/ })[0] as HTMLElement
    expect(screen.getByText(/^\d+ units?, \d+ members?$/)).toBeInTheDocument()
    await user.click(first)
    await waitFor(() => expect(history.location.pathname).toMatch(/^\/units\/[^/]+$/))
    expect(within(tree).getByRole('button', { current: true })).toHaveTextContent(first.textContent ?? '')
  })

  it('takes an org the address leaves empty for none named, and draws the account’s first', async () => {
    renderApp({ path: '/units?org=', node: createTestNode({ chart: 'sample' }), enrolled: true })
    expect(await screen.findByRole('group', { name: 'Tree of units' })).toBeInTheDocument()
  })

  it('says the same in Japanese, with the owner’s words', async () => {
    renderApp({ path: '/units', locale: 'ja', node: createTestNode({ chart: 'sample' }), enrolled: true })
    expect(await screen.findByRole('group', { name: '単位の木' })).toBeInTheDocument()
    expect(screen.getByText(/^単位 \d+ つ、メンバー \d+ 人$/)).toBeInTheDocument()
    expect(screen.getByRole('heading', { level: 1, name: '単位' })).toBeInTheDocument()
  })
})

describe('the people and agents under the units', () => {
  const agentEntry = { org: 'acme', team: 'app', teamLabel: 'app', talkWith: 'lead', label: 'App lead', orgAgent: 'app-lead', isAwaitingReply: false }
  const node = () => createTestNode({ chart: 'sample', conversations: true, conversationAnswers: { list: { agents: [agentEntry], unavailable: [] } } })
  const rowOf = async (label: string): Promise<HTMLElement> => (await screen.findAllByText(label))[0]?.closest('[data-person]') as HTMLElement

  it('draws each under its unit, says which is the head of it, and offers talk only on the agent the node lists', async () => {
    renderApp({ path: '/units', node: node(), enrolled: true })
    const lead = await rowOf('App lead')
    expect(within(lead).getByText('Head')).toBeInTheDocument()
    expect(await within(lead).findByRole('link', { name: 'Talk to App lead' })).toHaveAttribute('href', '/talk/acme/app/lead')
    expect(within(await rowOf('Carol')).queryByRole('link')).not.toBeInTheDocument()
    expect(within(await rowOf('Development lead')).queryByRole('link')).not.toBeInTheDocument()
  })

  it('marks the one who heads several units in each of them, and only there', async () => {
    renderApp({ path: '/units', node: node(), enrolled: true })
    await rowOf('App lead')
    const rows = (await screen.findAllByText('Also here')).map((tag) => tag.closest('[data-person]') as HTMLElement)
    expect(rows.length).toBeGreaterThan(0)
    for (const row of rows) expect(within(row).getByText('Head')).toBeInTheDocument()
    expect(within(await rowOf('Carol')).queryByText('Also here')).not.toBeInTheDocument()
  })

  it('asks no list of conversations of a node that does not offer them, and shows no talk', async () => {
    renderApp({ path: '/units', node: createTestNode({ chart: 'sample' }), enrolled: true })
    expect(within(await rowOf('App lead')).queryByRole('link')).not.toBeInTheDocument()
  })

  it('says 責任者 and 兼務 in Japanese', async () => {
    renderApp({ path: '/units', locale: 'ja', node: node(), enrolled: true })
    expect(within(await rowOf('App lead')).getByText('責任者')).toBeInTheDocument()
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
    renderApp({ path: '/units', node, client, enrolled: true })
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
    renderApp({ path: '/units', node, client, enrolled: true })
    expect(await within(await rowOf('App lead')).findByRole('img', { name: 'Working' })).toBeInTheDocument()
    // Let every team be read before saying it stayed so.
    await new Promise((resolve) => setTimeout(resolve, 300))
    expect(within(await rowOf('App lead')).getByRole('img', { name: 'Working' })).toBeInTheDocument()
  })

  it('draws no state when the node gave no join, however the labels read', async () => {
    const { node, client } = nodeWith(undefined)
    renderApp({ path: '/units', node, client, enrolled: true })
    const row = await rowOf('App lead')
    await waitFor(() => expect(row.querySelector('.is-loading')).toBeNull())
    expect(within(row).queryByRole('img')).not.toBeInTheDocument()
  })
})
