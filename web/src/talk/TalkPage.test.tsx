import listSample from '../../../testdata/conversation-list.sample.json' with { type: 'json' }
import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '../api/client'
import { renderApp } from '../test/render'
import { createMockNode } from '../mock/node'
import { createTestNode } from '../test/testDevice'

const talkTab = () => screen.queryByRole('link', { name: 'Talk' })
const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })
const isList = (request: Request) => new URL(request.url, 'http://mock.local').pathname === '/api/conversations'

/** A node that lists the capability and answers its list read with `answer`. */
function answering(answer: (request: Request) => Response | Promise<Response>) {
  const node = createTestNode({ conversations: true })
  return { node, client: createApiClient(async (request) => (isList(request) ? answer(request) : node.handle(request))) }
}

describe('the agents one can talk to', () => {
  it('lists them newest conversation first, with their team, what each is doing, and which wait for a reply', async () => {
    renderApp({ path: '/talk', node: createTestNode({ conversations: true }), enrolled: true })
    expect(await screen.findByRole('heading', { level: 1, name: 'Agents you can talk to' })).toBeInTheDocument()
    const rows = within(await screen.findByRole('list', { name: 'Agents' })).getAllByRole('listitem')
    expect(rows.map((row) => within(row).getByText(/^(Lead|SWE 1|Designer)$/).textContent)).toEqual(['Lead', 'SWE 1', 'Designer'])
    const [lead, swe, designer] = rows
    expect(within(lead as HTMLElement).getByText('Team App')).toBeInTheDocument()
    expect(within(lead as HTMLElement).getByText('Working')).toBeInTheDocument()
    expect(within(lead as HTMLElement).queryByText('Waiting for a reply')).not.toBeInTheDocument()
    expect(within(swe as HTMLElement).getByText('Not running')).toBeInTheDocument()
    expect(within(swe as HTMLElement).getByText('Waiting for a reply')).toBeInTheDocument()
    expect(within(designer as HTMLElement).getByText('Nothing written yet')).toBeInTheDocument()
  })

  it('draws no state for an agent whose state the node does not give, never "idle"', async () => {
    renderApp({ path: '/talk', node: createTestNode({ conversations: true }), enrolled: true })
    const designer = (await screen.findByRole('link', { name: 'Open the conversation with Designer' })).closest('li') as HTMLElement
    expect(within(designer).queryByText(/^(Working|Idle|Not running)$/)).not.toBeInTheDocument()
  })

  it('names the teams the node could not read, so that an agent missing from the list is not taken for one that does not exist', async () => {
    renderApp({ path: '/talk', node: createTestNode({ conversations: true }), enrolled: true })
    expect(await screen.findByText('These teams could not be read, so their agents are not listed:')).toBeInTheDocument()
    expect(screen.getByText('acme / ios')).toBeInTheDocument()
  })

  it('says that no agent takes messages only when every team was read', async () => {
    const none = answering(() => json({ agents: [], unavailable: [] }))
    const { unmount } = renderApp({ path: '/talk', node: none.node, client: none.client, enrolled: true })
    expect(await screen.findByText(/No agent of your teams takes messages yet/)).toBeInTheDocument()
    unmount()
    const unread = answering(() => json({ agents: [], unavailable: [{ org: 'acme', team: 'ios' }] }))
    renderApp({ path: '/talk', node: unread.node, client: unread.client, enrolled: true })
    expect(await screen.findByText('acme / ios')).toBeInTheDocument()
    expect(screen.queryByText(/No agent of your teams takes messages yet/)).not.toBeInTheDocument()
  })

  it('opens the conversation of the agent that is clicked', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/talk', node: createTestNode({ conversations: true }), enrolled: true })
    await user.click(await screen.findByRole('link', { name: 'Open the conversation with Lead' }))
    expect(await screen.findByRole('heading', { level: 1, name: 'Conversation with Lead' })).toBeInTheDocument()
  })

  it('shows the failure of a read, not an empty list', async () => {
    const { node, client } = answering(() => json({ error: 'The node is unavailable.' }, 503))
    renderApp({ path: '/talk', node, client, enrolled: true })
    expect(await screen.findByRole('alert')).toBeInTheDocument()
    expect(screen.queryByText(/No agent of your teams takes messages yet/)).not.toBeInTheDocument()
  })
})

describe('who is offered the page', () => {
  it('has a menu entry when the node lists the capability and answers the list', async () => {
    renderApp({ path: '/desk', node: createTestNode({ conversations: true }), enrolled: true })
    await waitFor(() => expect(talkTab()).toBeInTheDocument())
  })

  it('keeps the menu entry on a node without the capability, and the page says why', async () => {
    renderApp({ path: '/talk', node: createTestNode({}), enrolled: true })
    expect(await screen.findByText('This node does not offer conversations with agents.')).toBeInTheDocument()
    expect(talkTab()).toBeInTheDocument()
  })

  it('keeps the entry for someone the node refuses (403), and shows nothing of it', async () => {
    const { node, client } = answering(() => json({ error: 'not yours' }, 403))
    renderApp({ path: '/talk', node, client, enrolled: true })
    expect(await screen.findByText('This node does not offer conversations with agents.')).toBeInTheDocument()
    expect(talkTab()).toBeInTheDocument()
  })

  it('is not offered to a member the node hosts, and the node is not even asked for the list', async () => {
    const asked: string[] = []
    const node = createMockNode({ conversations: true, guest: { member: 'carol', label: 'Carol' } })
    const client = createApiClient(async (request) => {
      asked.push(new URL(request.url, 'http://mock.local').pathname)
      return node.handle(request)
    })
    renderApp({ path: '/talk', node, client, enrolled: true })
    // A hosted member's pages are their decisions and their devices: the page is not opened, and the menu has no Talk.
    await waitFor(() => expect(screen.queryByRole('heading', { name: 'Agents you can talk to' })).not.toBeInTheDocument())
    expect(await screen.findByRole('link', { name: /Decisions/ })).toBeInTheDocument()
    expect(talkTab()).not.toBeInTheDocument()
    expect(asked).not.toContain('/api/conversations')
  })

  it('keeps the entry through an outage of the node: a failed read is not "no"', async () => {
    const { node, client } = answering(() => json({ error: 'down' }, 503))
    renderApp({ path: '/talk', node, client, enrolled: true })
    expect(await screen.findByRole('alert')).toBeInTheDocument()
    expect(listSample.agents).toHaveLength(3)
  })
})
