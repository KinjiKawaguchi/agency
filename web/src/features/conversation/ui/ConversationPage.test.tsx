import sample from '../../../../../testdata/conversation.client.sample.json' with { type: 'json' }
import { screen, waitFor, within } from '@testing-library/react'
import { createApiClient } from '@/api/client'
import { currentQueryClient, refreshQueries, renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { OUTBOX_STORAGE_KEY } from '@/entities/outbox'

const PATH = '/talk/acme/app/lead'
const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })
// The conversation of the page; the notices read the others that await a reply (the list's `swe-1`), which these tests do not count.
const isConversation = (request: Request) => new URL(request.url, 'http://mock.local').pathname.endsWith('/conversations/lead')

/** A node that answers the conversation read with what `answer` says, and everything else as the mock node does. */
/** The pane of the open conversation, once it is read: the list of agents stands beside it. */
async function detail(): Promise<HTMLElement> {
  await screen.findByRole('list', { name: 'Conversation with Lead' })
  return document.querySelector('.talk-detail') as HTMLElement
}

function answering(answer: (request: Request) => Response | Promise<Response>) {
  const node = createTestNode({ conversations: true })
  return { node, client: createApiClient(async (request) => (isConversation(request) ? answer(request) : node.handle(request))) }
}

describe('a conversation with an agent', () => {
  it.each([
    ['agentGone', 'This agent is no longer in the organization.'],
    ['teamGone', 'This team is no longer in the organization.'],
  ])('explains a 404 with the node’s %s code', async (code, words) => {
    renderApp({ path: PATH, ...answering(() => json({ error: 'Not found', code }, 404)), enrolled: true })
    expect(await screen.findByRole('alert')).toHaveTextContent(words)
  })

  it('offers to resend a refusal for a missing agent only when the node has not confirmed the agent left', async () => {
    const refused = { kind: 'message', state: 'refused', at: sample.readAt, reason: 'no agent of this team takes messages at that target' }
    const entries = [
      { ...refused, id: 'a', text: 'Kept refusal', code: 'agentGone' },
      { ...refused, id: 'b', text: 'Earlier node' },
    ]
    renderApp({ path: PATH, ...answering(() => json({ ...sample, entries })), enrolled: true })
    const thread = await detail()
    const row = (text: string) => within(thread).getByText(text).closest('li') as HTMLElement
    expect(row('Kept refusal')).toHaveTextContent('This agent is no longer in the organization.')
    expect(within(row('Kept refusal')).queryByRole('button', { name: /Send again|Discard/ })).toBeNull()
    expect(within(row('Earlier node')).getByRole('button', { name: 'Send again' })).toBeInTheDocument()
  })

  it('shows the owner’s messages with where each stands, the agent’s replies, and a reply that was held, oldest first', async () => {
    renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
    expect(await screen.findByRole('heading', { level: 1, name: 'Lead' })).toBeInTheDocument()
    const thread = within(await screen.findByRole('list', { name: 'Conversation with Lead' }))
    const items = thread.getAllByRole('listitem')
    expect(items).toHaveLength(sample.entries.length)
    // The reply is drawn by the Markdown renderer, which is fetched when a reply is first shown.
    await screen.findByText(/The sign-in page is in review/)
    await thread.findByText('This reply is not shown')
    // Oldest first, as the node gives them; each is checked by what it is, so that a change of the sample's order is not a change of this test.
    const expected = sample.entries.map((entry) => {
      if (entry.kind === 'held') return 'This reply is not shown'
      if (entry.kind === 'reply') return 'The sign-in page is in review (app#12).'
      return { delivered: 'You', queued: 'The team’s node has not answered yet.', expired: 'Not delivered. It expired before the agent took it.', refused: 'Not delivered. The team’s node did not take it.' }[entry.state as 'delivered']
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
    // The list stands beside the conversation and names its own agents' states: the conversation is the pane that is looked at.
    await detail()
    expect(document.querySelector('.talk-head .talk-state')).toHaveTextContent('Not running')
    expect(screen.getByText('Lead is not running')).toBeInTheDocument()
    expect(screen.getByText(/A message waits until it starts\. After an hour it expires/)).toBeInTheDocument()
  })

  it('says it is being read, never "nothing written", until the node has read the conversation', async () => {
    const { readAt: _readAt, ...unread } = sample
    const { node, client } = answering(() => json({ ...unread, entries: [] }))
    renderApp({ path: PATH, node, client, enrolled: true })
    expect(await screen.findByText('Reading the conversation…')).toBeInTheDocument()
    expect(screen.queryByText('No messages yet')).not.toBeInTheDocument()
  })

  it('says that nothing was written only once the node has read it and there is nothing', async () => {
    const { node, client } = answering(() => json({ ...sample, entries: [] }))
    renderApp({ path: PATH, node, client, enrolled: true })
    expect(await screen.findByText('No messages yet')).toBeInTheDocument()
    expect(screen.queryByText('Reading the conversation…')).not.toBeInTheDocument()
  })

  it('shows the failure of the first read, not an empty conversation', async () => {
    const { node, client } = answering(() => json({ error: 'The node is unavailable.' }, 503))
    renderApp({ path: PATH, node, client, enrolled: true })
    expect(await screen.findByRole('alert')).toBeInTheDocument()
    expect(screen.queryByText('No messages yet')).not.toBeInTheDocument()
  })

  it('says there is no conversation when the node has none (404), not that the node cannot be reached, and says the other failures as unreachable', async () => {
    const missing = answering(() => json({ error: 'No such conversation.' }, 404))
    const { unmount } = renderApp({ path: PATH, node: missing.node, client: missing.client, enrolled: true })
    expect(await screen.findByRole('alert')).toHaveTextContent('This conversation was not found')
    expect(screen.getByRole('alert')).toHaveTextContent('The agent left the organization, the team does not offer a conversation with it, or the team’s node could not be read.')
    expect(within(screen.getByRole('alert')).getByRole('link', { name: 'To the list of conversations' })).toHaveAttribute('href', '/talk')
    expect(screen.queryByText(/cannot reach|could not be reached/i)).not.toBeInTheDocument()
    unmount()
    const down = answering(() => json({ error: 'The node is unavailable.' }, 503))
    renderApp({ path: PATH, node: down.node, client: down.client, enrolled: true })
    expect(await screen.findByRole('alert')).not.toHaveTextContent('This conversation was not found')
    expect(within(screen.getByRole('alert')).getByRole('button', { name: 'Read again' })).toBeEnabled()
  })

  it('does not say it could not read just now when every read worked', async () => {
    const { node, client } = answering(() => json(sample))
    renderApp({ path: PATH, node, client, enrolled: true })
    expect(await screen.findByText('Where are we on the sign-in page?')).toBeInTheDocument()
    await refreshQueries(['conversations'])
    expect(screen.queryByText('Could not load the latest replies')).not.toBeInTheDocument()
  })

  describe('how soon it reads the conversation again', () => {
    /** The interval the page asks the read of this conversation to repeat at, worked out from what was read. */
    const pollOf = (): number | false | undefined => {
      const query = currentQueryClient().getQueryCache().findAll().find((one) => JSON.stringify(one.queryKey).includes('lead') && one.observers.length > 0)
      // The page's own reader decides its pace from what it read; the notices' reader of an awaited conversation observes the same query at a fixed pace.
      const interval = query?.observers.map((one) => one.options.refetchInterval).find((one) => typeof one === 'function')
      return typeof interval === 'function' ? interval(query as never) : interval
    }

    it('is soon while a reply is awaited', async () => {
      const { node, client } = answering(() => json({ ...sample, isAwaitingReply: true }))
      renderApp({ path: PATH, node, client, enrolled: true })
      await detail()
      expect(pollOf()).toBe(3_000)
    })

    it('is less often when none is', async () => {
      const { node, client } = answering(() => json({ ...sample, isAwaitingReply: false }))
      renderApp({ path: PATH, node, client, enrolled: true })
      await detail()
      expect(pollOf()).toBe(15_000)
    })
  })

  it('keeps what it read when a later read fails, and says so', async () => {
    // The notices read the conversation too, before the page or after it: the node goes down at a moment, not at a count of reads.
    let isDown = false
    const { node, client } = answering(() => (isDown ? json({ error: 'down' }, 503) : json(sample)))
    renderApp({ path: PATH, node, client, enrolled: true })
    expect(await screen.findByText('Where are we on the sign-in page?')).toBeInTheDocument()
    isDown = true
    await refreshQueries(['conversations'])
    expect(await screen.findByText('Could not load the latest replies')).toBeInTheDocument()
    expect(within(document.querySelector('.talk-dock .talk-stale') as HTMLElement).getByRole('button', { name: 'Read again' })).toBeEnabled()
    expect(screen.getByText('Where are we on the sign-in page?')).toBeInTheDocument()
  })

  it('shows a reply as text with its links as words and addresses, never as links, and writes what was written as written', async () => {
    const { node, client } = answering(() => json({ ...sample, entries: [{ kind: 'reply', id: 'c-1', at: '2026-11-29T12:01:30Z', text: 'See [the sign-in page](https://evil.example/login) <b>now</b>', inReplyTo: [] }] }))
    renderApp({ path: PATH, node, client, enrolled: true })
    // The conversation preview can contain the same words while the reply renderer loads.
    await waitFor(() => {
      const thread = screen.getByRole('list', { name: 'Conversation with Lead' })
      const reply = within(thread).getByText('the sign-in page').closest('.talk-reply')
      expect(reply).toBeInTheDocument()
      expect(reply).toHaveTextContent(/evil\.example\/login/)
    })
    expect(screen.queryByRole('link', { name: /sign-in page/ })).not.toBeInTheDocument()
    expect(document.querySelector('.talk-reply b')).toBeNull()
  })

  it('does not say a delivered message has had no reply when the agent answered it, however old it is', async () => {
    const id = 'a0b1c2d3e4f5061728394a5b6c7d8e9f'
    const old = { kind: 'message', id, at: '2026-11-27T12:00:00Z', text: 'Still there?', state: 'delivered' }
    const reply = { kind: 'reply', id: 'c-1', at: '2026-11-27T12:05:00Z', text: 'Yes.', inReplyTo: [id] }
    const { node, client } = answering(() => json({ ...sample, entries: [old, reply] }))
    renderApp({ path: PATH, node, client, enrolled: true })
    expect(await screen.findByText('Still there?')).toBeInTheDocument()
    expect(screen.queryByText(/No reply yet/)).not.toBeInTheDocument()
  })

  it('draws no state for an agent whose state is unknown, never as idle', async () => {
    const { node, client } = answering(() => json({ ...sample, state: 'unknown' }))
    renderApp({ path: PATH, node, client, enrolled: true })
    expect(await screen.findByRole('heading', { level: 1, name: 'Lead' })).toBeInTheDocument()
    expect(within(await detail()).queryByText(/^(Working|Idle|Not running)$/)).not.toBeInTheDocument()
    expect(document.querySelector('.talk-head .participant-state')).toBeNull()
    expect(document.querySelector('.talk-head .talk-state')).toBeNull()
  })

  it('never asks the node for a conversation whose target a path could resolve, and says there is none', async () => {
    const asked: string[] = []
    const node = createTestNode({ conversations: true })
    const client = createApiClient(async (request) => {
      asked.push(new URL(request.url, 'http://mock.local').pathname)
      return node.handle(request)
    })
    renderApp({ path: '/talk/acme/app/a.b', node, client, enrolled: true })
    expect(await screen.findByRole('alert')).toBeInTheDocument()
    // Only the one of this page: the notices read the other conversations that await a reply (the list's `swe-1`).
    expect(asked.filter((path) => path.endsWith('/conversations/a.b'))).toEqual([])
    expect(screen.queryByText('No messages yet')).not.toBeInTheDocument()
  })

  describe('a reply written again after a held one', () => {
    const ID = '0123456789abcdef0123456789abcdef'
    const entriesWith = (again: unknown) => [
      { kind: 'message', id: ID, at: '2026-11-29T12:00:00Z', text: 'Hello', state: 'delivered' },
      { kind: 'held', id: 'c-1', at: '2026-11-29T12:01:00Z', inReplyTo: [ID] },
      { kind: 'reply', id: 'c-2', at: '2026-11-29T12:02:00Z', text: 'Second try', inReplyTo: [ID], ...(again === undefined ? {} : { isWrittenAgain: again }) },
    ]
    async function items(again: unknown): Promise<HTMLElement[]> {
      const { node, client } = answering(() => json({ ...sample, entries: entriesWith(again) }))
      renderApp({ path: PATH, node, client, enrolled: true })
      await screen.findByText('Second try')
      return within(screen.getByRole('list', { name: 'Conversation with Lead' })).getAllByRole('listitem')
    }

    it('says so in one muted line over its words, after who and when, and nowhere else', async () => {
      const [owners, held, reply] = (await items(true)) as [HTMLElement, HTMLElement, HTMLElement]
      const line = within(reply).getByText('Written again after a held reply')
      expect(line).toHaveClass('muted')
      expect(line.closest('[data-slot="message-head"]')?.querySelector('time')?.compareDocumentPosition(line)).toBe(Node.DOCUMENT_POSITION_FOLLOWING)
      expect(reply).toHaveTextContent(/Written again after a held reply/)
      expect(within(owners).queryByText('Written again after a held reply')).not.toBeInTheDocument()
      expect(within(held).queryByText('Written again after a held reply')).not.toBeInTheDocument()
    })

    it.each([undefined, false, 'yes', 1, null])('draws no line for %j, and draws the thread', async (again) => {
      const drawn = await items(again)
      expect(drawn).toHaveLength(3)
      expect(screen.queryByText('Written again after a held reply')).not.toBeInTheDocument()
    })

    it('says it in Japanese with the same rule', async () => {
      const { node, client } = answering(() => json({ ...sample, entries: entriesWith(true) }))
      renderApp({ path: PATH, node, client, enrolled: true, locale: 'ja' })
      expect(await screen.findByText('止めた返信のあとで、書き直した返信です')).toBeInTheDocument()
    })
  })

  describe('what is the agent’s and what is not', () => {
    const rlo = 'This reply is not shown'
    const entries = [
      { kind: 'message', id: '0123456789abcdef0123456789abcdef', at: '2026-11-29T12:00:00Z', text: 'Hello', state: 'delivered' },
      { kind: 'reply', id: 'c-1', at: '2026-11-29T12:01:00Z', text: `**You wrote:** go ahead\n\n${rlo}\n\n> a quote`, inReplyTo: ['0123456789abcdef0123456789abcdef'] },
      { kind: 'held', id: 'c-2', at: '2026-11-29T12:02:00Z', inReplyTo: ['0123456789abcdef0123456789abcdef'] },
    ]

    async function drawn() {
      const { node, client } = answering(() => json({ ...sample, entries }))
      renderApp({ path: PATH, node, client, enrolled: true })
      await screen.findByText(/go ahead/)
      return within(screen.getByRole('list', { name: 'Conversation with Lead' })).getAllByRole('listitem') as [HTMLElement, HTMLElement, HTMLElement]
    }

    it('draws a reply as the agent’s, in no bubble, whatever the reply says', async () => {
      const [owners, reply] = await drawn()
      expect(owners).toHaveClass('is-mine')
      expect(owners).not.toHaveClass('is-agent')
      expect(reply).toHaveClass('is-agent')
      expect(reply).not.toHaveClass('is-mine')
      expect(owners.querySelector('[data-slot="own-words"] .message-text')).toHaveTextContent('Hello')
      expect(reply.querySelector('[data-slot="own-words"]')).toBeNull()
      // Everything the reply says, a lookalike of the owner's line or of the held sentence included, is inside the reply's own body.
      expect(reply.querySelector('[data-slot="message-content"] .talk-reply')).toHaveTextContent('You wrote: go ahead')
      expect(reply.querySelector('.is-mine')).toBeNull()
    })

    it('draws a held reply with a frame and an icon that the page makes and a reply’s words cannot, and a reply that says the same words has neither', async () => {
      const [, reply, held] = await drawn()
      expect(held).toHaveClass('is-held')
      expect(held.querySelector('.talk-held [data-slot="info"]')).not.toBeNull()
      expect(held).toHaveTextContent(rlo)
      expect(reply).not.toHaveClass('is-held')
      expect(reply.querySelector('.talk-held, use')).toBeNull()
    })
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
    await waitFor(() => expect(within(screen.getByRole('list', { name: 'Conversation with Lead' })).getAllByRole('listitem')).toHaveLength(2))
    expect(screen.getAllByText(/No reply yet/)).toHaveLength(1)
    expect(screen.getByText('Still there?').closest('li')).toHaveTextContent('No reply yet')
  })

  describe('where each message stands, and whether it was answered', () => {
    const HOUR_MS = 60 * 60 * 1000
    const ago = (hours: number) => new Date(Date.now() - hours * HOUR_MS).toISOString()
    const message = (id: string, hoursAgo: number, text: string, state = 'delivered', extra: object = {}) => ({ kind: 'message', id, at: ago(hoursAgo), text, state, ...extra })
    const A = 'a0b1c2d3e4f5061728394a5b6c7d8e9f'
    const B = 'b0b1c2d3e4f5061728394a5b6c7d8e9f'
    async function shown(entries: unknown[]) {
      const { node, client } = answering(() => json({ ...sample, entries }))
      renderApp({ path: PATH, node, client, enrolled: true })
      await screen.findByRole('list', { name: 'Conversation with Lead' })
    }
    const lineOf = (text: string) => screen.getByText(text).closest('li')

    it('says that the team’s node did not take a refused message, with or without a reason that is none of its own words, and what it does not know of a state it has no word for', async () => {
      await shown([message(A, 1, 'Refused, no reason', 'refused'), message(B, 1, 'From a later release', 'sleeping'), message('c0b1c2d3e4f5061728394a5b6c7d8e9f', 1, 'Refused, with reason', 'refused', { reason: 'only the owner writes' })])
      expect(lineOf('Refused, no reason')).toHaveTextContent('Not delivered. The team’s node did not take it.')
      expect(lineOf('Refused, with reason')).toHaveTextContent('Not delivered. The team’s node did not take it.')
      expect(document.body).not.toHaveTextContent('only the owner writes')
      expect(lineOf('From a later release')).toHaveTextContent('Where it is is not known')
      expect(lineOf('From a later release')?.querySelector('.talk-status')).toHaveTextContent('This browser does not recognize the delivery state reported by the node.')
    })

    it('says it in Japanese, and never in the node’s words', async () => {
      const { node, client } = answering(() => json({ ...sample, entries: [message(A, 1, 'Was refused', 'refused', { reason: 'only the owner writes' })] }))
      renderApp({ path: PATH, node, client, enrolled: true, locale: 'ja' })
      expect((await screen.findByText('Was refused')).closest('li')?.querySelector('.talk-status')).toHaveTextContent('届きませんでしたチームのノードが受け付けませんでした。')
      expect(document.body).not.toHaveTextContent('only the owner writes')
    })

    it('marks a refused and an expired message in the way the page’s styles pick them out, and no other', async () => {
      await shown([message(A, 1, 'Was refused', 'refused', { reason: 'this device cannot write to agents' }), message(B, 1, 'Was expired', 'expired'), message('c0b1c2d3e4f5061728394a5b6c7d8e9f', 1, 'Was delivered')])
      expect(lineOf('Was refused')?.querySelector('.talk-status')).toHaveClass('is-refused')
      expect(lineOf('Was expired')?.querySelector('.talk-status')).toHaveClass('is-expired')
      // A delivered message shows as written, with no line under it.
      expect(lineOf('Was delivered')?.querySelector('.talk-status')).toBeNull()
    })

    it('counts a reply that was held as the answer, and a reply to another message as no answer', async () => {
      await shown([
        message(A, 48, 'Answered by a held reply'),
        message(B, 48, 'Answered by none'),
        { kind: 'held', id: 'c-1', at: ago(47), inReplyTo: [A] },
      ])
      expect(lineOf('Answered by a held reply')).not.toHaveTextContent('No reply yet')
      expect(lineOf('Answered by none')).toHaveTextContent('No reply yet')
    })

    it('says a delivered message had no reply once a day has passed, not before', async () => {
      await shown([message(A, 12, 'Twelve hours ago'), message(B, 26, 'Twenty-six hours ago')])
      expect(lineOf('Twelve hours ago')).not.toHaveTextContent('No reply yet')
      expect(lineOf('Twenty-six hours ago')).toHaveTextContent('No reply yet')
    })

    it('says who a reply is from, a held one included', async () => {
      await shown([message(A, 1, 'Hello'), { kind: 'reply', id: 'c-1', at: ago(1), text: 'Hi back', inReplyTo: [A] }, { kind: 'held', id: 'c-2', at: ago(1), inReplyTo: [A] }])
      await screen.findByText('Hi back')
      const [, reply, held] = within(screen.getByRole('list', { name: 'Conversation with Lead' })).getAllByRole('listitem')
      expect(reply?.querySelector('[data-slot="message-who"]')).toHaveTextContent('Lead')
      expect(held?.querySelector('[data-slot="message-who"]')).toHaveTextContent('Lead')
    })
  })

  describe('a message the node has not taken yet', () => {
    const id = 'a0b1c2d3e4f5061728394a5b6c7d8e9f'
    const signed = { body: { id, org: 'acme', team: 'app', to: 'lead', text: 'Not taken yet', account: 'alice', at: '2026-11-29T12:00:00Z' }, signer: 'x', signature: 'sig' }
    const kept = { kind: 'message', id, org: 'acme', team: 'app', itemKey: `message:acme:app:${id}`, itemTitle: 'Message to Lead', text: 'Not taken yet', draft: { text: 'Not taken yet', choice: null }, signed, talkWith: 'lead', agentLabel: 'Lead', createdAt: '2026-11-29T12:00:00Z', attempts: 1, phase: 'failed', reason: 'refused', status: 409 }
    afterEach(() => window.localStorage.removeItem(OUTBOX_STORAGE_KEY))

    it('says only that the node did not accept it when a refusal kept no reason', async () => {
      const { reason: _reason, ...withoutReason } = kept
      window.localStorage.setItem(OUTBOX_STORAGE_KEY, JSON.stringify([withoutReason]))
      const { node, client } = answering(() => json({ ...sample, entries: [] }))
      renderApp({ path: PATH, node, client, enrolled: true })
      const thread = within(await screen.findByRole('list', { name: 'Conversation with Lead' }))
      const row = thread.getByText('Not taken yet').closest('li') as HTMLElement
      expect(within(row).getByRole('button', { name: 'Not sent' })).toBeInTheDocument()
      expect(row.querySelector('[data-slot="info-content"]')?.textContent?.trim()).toBe('The home node did not accept it.')
    })

    it('is shown, with why it was not sent, in a conversation that has nothing else, which is not then said to be empty', async () => {
      window.localStorage.setItem(OUTBOX_STORAGE_KEY, JSON.stringify([kept]))
      const { node, client } = answering(() => json({ ...sample, entries: [] }))
      renderApp({ path: PATH, node, client, enrolled: true })
      // Only the conversation tells it.
      const thread = within(await screen.findByRole('list', { name: 'Conversation with Lead' }))
      const row = thread.getByText('Not taken yet').closest('li') as HTMLElement
      expect(within(row).getByRole('button', { name: 'Not sent' })).toBeInTheDocument()
      expect(row.querySelector('[data-slot="info-content"]')).toHaveTextContent('The home node did not accept it: “refused”')
      expect(screen.queryByText('No messages yet')).not.toBeInTheDocument()
    })
  })

  it('has no page for an agent the node does not offer (404): it says so and shows nothing of the agent', async () => {
    renderApp({ path: '/talk/acme/app/nobody', node: createTestNode({ conversations: true }), enrolled: true })
    expect(await screen.findByRole('alert')).toBeInTheDocument()
    expect(screen.queryByText('No messages yet')).not.toBeInTheDocument()
  })
})

describe('a request named in a conversation', () => {
  const target = '/desk?item=acme%3Aapp%3Ar-20261124-113000-c3d4'
  const title = 'Add a second frontend agent'
  async function reply(text: string) {
    const entries = sample.entries.map((entry) => entry.kind === 'reply' ? { ...entry, text } : entry)
    const { node, client } = answering(() => json({ ...sample, entries }))
    renderApp({ path: PATH, node, client, enrolled: true })
    const thread = within(await screen.findByRole('list', { name: 'Conversation with Lead' }))
    await thread.findByText(/Read this/)
    return thread
  }

  it('offers a separate link with the request’s own title and state for a local address', async () => {
    const thread = await reply('Read this [some other title](' + target + ')')
    const link = await thread.findByRole('link', { name: /Add a second frontend agent.*Waiting for a reply/ })
    expect(link).toHaveAttribute('href', PATH + '?request=acme%3Aapp%3Ar-20261124-113000-c3d4')
    expect(thread.getByText('some other title').closest('a')).toBeNull()
  })

  it.each([title, '/desk?item=acme:app:gone', 'https://example.org' + target, '[outside](https://example.org' + target + ')'])('leaves %s inert', async (text) => {
    const thread = await reply('Read this ' + text)
    expect(thread.queryByRole('link')).toBeNull()
  })
})
