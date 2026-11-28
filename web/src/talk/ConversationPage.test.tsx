import sample from '../../../testdata/conversation.client.sample.json' with { type: 'json' }
import { screen, waitFor, within } from '@testing-library/react'
import { createApiClient } from '../api/client'
import { refreshQueries, renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'

const PATH = '/talk/acme/app/lead'
const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })
const isConversation = (request: Request) => new URL(request.url, 'http://mock.local').pathname.includes('/conversations/')

/** A node that answers the conversation read with what `answer` says, and everything else as the mock node does. */
function answering(answer: (request: Request) => Response | Promise<Response>) {
  const node = createTestNode({ conversations: true })
  return { node, client: createApiClient(async (request) => (isConversation(request) ? answer(request) : node.handle(request))) }
}

describe('a conversation with an agent', () => {
  it('shows the owner’s messages with where each stands, the agent’s replies, and a reply that was held, oldest first', async () => {
    renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
    expect(await screen.findByRole('heading', { level: 1, name: 'Conversation with Lead' })).toBeInTheDocument()
    const thread = within(await screen.findByRole('list', { name: 'Conversation with Lead' }))
    const items = thread.getAllByRole('listitem')
    expect(items).toHaveLength(sample.entries.length)
    // The reply is drawn by the Markdown renderer, which is fetched when a reply is first shown.
    await screen.findByText(/The sign-in page is in review/)
    // Oldest first, as the node gives them; each is checked by what it is, so that a change of the sample's order is not a change of this test.
    const expected = sample.entries.map((entry) => {
      if (entry.kind === 'held') return 'This reply was held: it looked as if it held a secret.'
      if (entry.kind === 'reply') return 'The sign-in page is in review (app#12).'
      return { delivered: 'Delivered to Lead', queued: 'Waiting for Lead', expired: 'Not delivered: it expired', refused: 'Not delivered: this device cannot write to agents' }[entry.state as 'delivered']
    })
    items.forEach((item, index) => expect(item).toHaveTextContent(expected[index] ?? ''))
    const textOf = (index: number) => sample.entries[index]?.text
    items.forEach((item, index) => {
      if (sample.entries[index]?.kind === 'message') expect(item).toHaveTextContent(textOf(index) ?? '')
    })
    const heldItem = items[sample.entries.findIndex((entry) => entry.kind === 'held')]
    expect(heldItem).not.toHaveTextContent('sk-')
  })

  it('says what the agent is doing as its team’s runtime says it, and that a message waits when its session is not running', async () => {
    const { node, client } = answering(() => json({ ...sample, state: 'away' }))
    renderApp({ path: PATH, node, client, enrolled: true })
    expect(await screen.findByText('Not running')).toBeInTheDocument()
    expect(screen.getByText(/Its session is not running/)).toBeInTheDocument()
  })

  it('says it is being read, never "nothing written", until the node has read the conversation', async () => {
    const { readAt: _readAt, ...unread } = sample
    const { node, client } = answering(() => json({ ...unread, entries: [] }))
    renderApp({ path: PATH, node, client, enrolled: true })
    expect(await screen.findByText('Reading the conversation…')).toBeInTheDocument()
    expect(screen.queryByText('Nothing has been written yet.')).not.toBeInTheDocument()
  })

  it('says that nothing was written only once the node has read it and there is nothing', async () => {
    const { node, client } = answering(() => json({ ...sample, entries: [] }))
    renderApp({ path: PATH, node, client, enrolled: true })
    expect(await screen.findByText('Nothing has been written yet.')).toBeInTheDocument()
    expect(screen.queryByText('Reading the conversation…')).not.toBeInTheDocument()
  })

  it('shows the failure of the first read, not an empty conversation', async () => {
    const { node, client } = answering(() => json({ error: 'The node is unavailable.' }, 503))
    renderApp({ path: PATH, node, client, enrolled: true })
    expect(await screen.findByRole('alert')).toBeInTheDocument()
    expect(screen.queryByText('Nothing has been written yet.')).not.toBeInTheDocument()
  })

  it('keeps what it read when a later read fails, and says so', async () => {
    let reads = 0
    const { node, client } = answering(() => (++reads === 1 ? json(sample) : json({ error: 'down' }, 503)))
    renderApp({ path: PATH, node, client, enrolled: true })
    expect(await screen.findByText('Where are we on the sign-in page?')).toBeInTheDocument()
    await refreshQueries(['conversations'])
    expect(await screen.findByText('The conversation could not be read just now. What is shown is what was read last.')).toBeInTheDocument()
    expect(screen.getByText('Where are we on the sign-in page?')).toBeInTheDocument()
  })

  it('shows a reply as text with its links as words and addresses, never as links, and writes what was written as written', async () => {
    const { node, client } = answering(() => json({ ...sample, entries: [{ kind: 'reply', id: 'c-1', at: '2026-11-29T12:01:30Z', text: 'See [the sign-in page](https://evil.example/login) <b>now</b>', inReplyTo: [] }] }))
    renderApp({ path: PATH, node, client, enrolled: true })
    expect(await screen.findByText(/the sign-in page/)).toBeInTheDocument()
    expect(screen.queryByRole('link', { name: /sign-in page/ })).not.toBeInTheDocument()
    expect(screen.getByText(/evil\.example\/login/)).toBeInTheDocument()
    expect(document.querySelector('.talk-reply b')).toBeNull()
  })

  it('does not say a delivered message has had no reply when the agent answered it, however old it is', async () => {
    const id = 'a0b1c2d3e4f5061728394a5b6c7d8e9f'
    const old = { kind: 'message', id, at: '2026-11-27T12:00:00Z', text: 'Still there?', state: 'delivered' }
    const reply = { kind: 'reply', id: 'c-1', at: '2026-11-27T12:05:00Z', text: 'Yes.', inReplyTo: [id] }
    const { node, client } = answering(() => json({ ...sample, entries: [old, reply] }))
    renderApp({ path: PATH, node, client, enrolled: true })
    expect(await screen.findByText('Still there?')).toBeInTheDocument()
    expect(screen.getByText('Still there?').closest('li')).toHaveTextContent('Delivered to Lead')
    expect(screen.queryByText(/No reply yet/)).not.toBeInTheDocument()
  })

  it('draws no ring and no state for an agent whose state is unknown, never as idle', async () => {
    const { node, client } = answering(() => json({ ...sample, state: 'unknown' }))
    renderApp({ path: PATH, node, client, enrolled: true })
    expect(await screen.findByRole('heading', { level: 1, name: 'Conversation with Lead' })).toBeInTheDocument()
    expect(screen.queryByText(/^(Working|Idle|Not running)$/)).not.toBeInTheDocument()
    expect(document.querySelector('.talk-head .face')?.className).not.toMatch(/ring-/)
  })

  it('draws a reply as Markdown: emphasis and a list', async () => {
    const { node, client } = answering(() => json({ ...sample, entries: [{ kind: 'reply', id: 'c-1', at: '2026-11-29T12:01:30Z', text: 'It is **done**.\n\n- one\n- two', inReplyTo: [] }] }))
    renderApp({ path: PATH, node, client, enrolled: true })
    expect(await screen.findByText('done')).toHaveProperty('tagName', 'STRONG')
    expect(screen.getAllByRole('listitem').map((item) => item.textContent)).toEqual(expect.arrayContaining(['one', 'two']))
  })

  it('says that a delivered message has had no reply only after a day, and as words, not as a failure', async () => {
    const old = { kind: 'message', id: 'a0b1c2d3e4f5061728394a5b6c7d8e9f', at: '2026-11-27T12:00:00Z', text: 'Still there?', state: 'delivered' }
    const fresh = { kind: 'message', id: '0123456789abcdef0123456789abcdef', at: new Date().toISOString(), text: 'Any news?', state: 'delivered' }
    const { node, client } = answering(() => json({ ...sample, entries: [old, fresh] }))
    renderApp({ path: PATH, node, client, enrolled: true })
    await waitFor(() => expect(screen.getAllByText(/Delivered to Lead/)).toHaveLength(2))
    expect(screen.getAllByText(/No reply yet/)).toHaveLength(1)
    expect(screen.getByText('Still there?').closest('li')).toHaveTextContent('No reply yet')
  })

  it('has no page for an agent the node does not offer (404): it says so and shows nothing of the agent', async () => {
    renderApp({ path: '/talk/acme/app/nobody', node: createTestNode({ conversations: true }), enrolled: true })
    expect(await screen.findByRole('alert')).toBeInTheDocument()
    expect(screen.queryByText('Nothing has been written yet.')).not.toBeInTheDocument()
  })
})
