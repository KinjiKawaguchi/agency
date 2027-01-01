import sample from '../../../../../testdata/conversation.client.sample.json' with { type: 'json' }
import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, onTestFinished, vi } from 'vitest'
import { createApiClient } from '@/api/client'
import { refreshQueries, renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

const PATH = '/talk/acme/app/lead'
const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })
const isConversation = (request: Request) => new URL(request.url, 'http://mock.local').pathname.endsWith('/conversations/lead')

/** A node that answers the conversation with what `answer` says, as the mock node answers everything else. */
function answering(answer: () => unknown) {
  const node = createTestNode({ conversations: true })
  return { node, client: createApiClient(async (request) => (isConversation(request) ? json(answer()) : node.handle(request))) }
}

const hours = (count: number) => new Date(Date.now() - count * 60 * 60 * 1000).toISOString()
/** `count` messages of the owner's, the oldest first, each worded by its number. */
const written = (count: number) =>
  Array.from({ length: count }, (_, index) => ({ kind: 'message', id: index.toString(16).padStart(32, '0'), at: hours(count - index), text: `Message ${index + 1}`, state: 'delivered' }))

afterEach(() => vi.restoreAllMocks())

describe('a conversation read as a chat', () => {
  it('shows the newest eight entries, and the earlier ones on ask, the oldest on top and the newest at the bottom', async () => {
    const user = userEvent.setup()
    const { node, client } = answering(() => ({ ...sample, entries: written(12) }))
    renderApp({ path: PATH, node, client, enrolled: true })
    const thread = within(await screen.findByRole('list', { name: 'Conversation with Lead' }))
    expect(thread.getAllByRole('listitem').map((item) => item.querySelector('.message-text')?.textContent)).toEqual(Array.from({ length: 8 }, (_, index) => `Message ${index + 5}`))
    await user.click(screen.getByRole('button', { name: 'Show the 4 earlier entries' }))
    expect(thread.getAllByRole('listitem')).toHaveLength(12)
    expect(thread.getAllByRole('listitem')[0]).toHaveTextContent('Message 1')
    expect(screen.queryByRole('button', { name: /earlier entries/ })).not.toBeInTheDocument()
  })

  it('shows no fold for a conversation of eight entries or fewer', async () => {
    const { node, client } = answering(() => ({ ...sample, entries: written(8) }))
    renderApp({ path: PATH, node, client, enrolled: true })
    await screen.findByRole('list', { name: 'Conversation with Lead' })
    expect(screen.queryByRole('button', { name: /earlier entries/ })).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Go to the first entry' })).not.toBeInTheDocument()
  })

  it('takes the owner to the first entry on ask, with the whole thread drawn', async () => {
    const user = userEvent.setup()
    const scrolled: Element[] = []
    Element.prototype.scrollIntoView = function (this: Element) {
      scrolled.push(this)
    }
    onTestFinished(() => {
      delete (Element.prototype as { scrollIntoView?: unknown }).scrollIntoView
    })
    const { node, client } = answering(() => ({ ...sample, entries: written(12) }))
    renderApp({ path: PATH, node, client, enrolled: true })
    await screen.findByRole('list', { name: 'Conversation with Lead' })
    await user.click(screen.getByRole('button', { name: 'Go to the first entry' }))
    const thread = screen.getByRole('list', { name: 'Conversation with Lead' })
    expect(within(thread).getAllByRole('listitem')).toHaveLength(12)
    await waitFor(() => expect(scrolled).toContain(thread))
  })

  it('goes to the bottom when it is opened and when a reply comes to an owner who is there', async () => {
    Object.defineProperty(document.documentElement, 'scrollHeight', { configurable: true, value: 4000 })
    let entries: unknown[] = written(3)
    const { node, client } = answering(() => ({ ...sample, entries }))
    renderApp({ path: PATH, node, client, enrolled: true })
    await screen.findByText('Message 3')
    await waitFor(() => expect(document.documentElement.scrollTop).toBe(4000))
    // The thread grew under the owner, who did not scroll: a reply takes them to the newest entry.
    document.documentElement.scrollTop = 100
    entries = [...written(3), { kind: 'reply', id: 'c-9', at: hours(0), text: 'A new reply', inReplyTo: [] }]
    await refreshQueries(['conversations'])
    await screen.findByText('A new reply')
    await waitFor(() => expect(document.documentElement.scrollTop).toBe(4000))
    delete (document.documentElement as { scrollHeight?: number }).scrollHeight
  })

  it('leaves the place of an owner who reads above, says a reply came, and goes to the end on ask and when they write', async () => {
    const user = userEvent.setup()
    Object.defineProperty(document.documentElement, 'scrollHeight', { configurable: true, value: 4000 })
    onTestFinished(() => {
      delete (document.documentElement as { scrollHeight?: number }).scrollHeight
    })
    let entries: unknown[] = written(3)
    const { node, client } = answering(() => ({ ...sample, entries }))
    renderApp({ path: PATH, node, client, enrolled: true })
    await screen.findByText('Message 3')
    await waitFor(() => expect(document.documentElement.scrollTop).toBe(4000))
    // A browser says that the page was taken to its end.
    act(() => void document.dispatchEvent(new Event('scroll')))
    const readAbove = () =>
      act(() => {
        window.dispatchEvent(new Event('wheel'))
        document.documentElement.scrollTop = 100
        document.dispatchEvent(new Event('scroll'))
      })
    readAbove()
    expect(await screen.findByRole('button', { name: 'To the newest' })).toBeInTheDocument()

    entries = [...entries, { kind: 'reply', id: 'c-9', at: hours(0), text: 'A new reply', inReplyTo: [] }]
    await refreshQueries(['conversations'])
    await screen.findByText('A new reply')
    const newReply = await screen.findByRole('button', { name: 'New reply' })
    expect(document.documentElement.scrollTop).toBe(100)

    // Reading on downwards, still far from the end, they are still above it.
    act(() => {
      document.documentElement.scrollTop = 200
      document.dispatchEvent(new Event('scroll'))
    })
    expect(screen.getByRole('button', { name: 'New reply' })).toBeInTheDocument()

    await user.click(newReply)
    await waitFor(() => expect(document.documentElement.scrollTop).toBe(4000))
    act(() => void document.dispatchEvent(new Event('scroll')))
    expect(screen.queryByRole('button', { name: /^(New reply|To the newest)$/ })).not.toBeInTheDocument()

    readAbove()
    entries = [...entries, { kind: 'message', id: 'f'.repeat(32), at: hours(0), text: 'Written by me', state: 'delivered' }]
    await refreshQueries(['conversations'])
    await screen.findByText('Written by me')
    await waitFor(() => expect(document.documentElement.scrollTop).toBe(4000))
  })

  it('knows an owner who asked for the earlier entries is above the end, though they did not scroll', async () => {
    const user = userEvent.setup()
    Object.defineProperty(document.documentElement, 'scrollHeight', { configurable: true, value: 4000 })
    onTestFinished(() => {
      delete (document.documentElement as { scrollHeight?: number }).scrollHeight
    })
    let entries: unknown[] = written(12)
    const { node, client } = answering(() => ({ ...sample, entries }))
    renderApp({ path: PATH, node, client, enrolled: true })
    await screen.findByText('Message 12')
    await waitFor(() => expect(document.documentElement.scrollTop).toBe(4000))
    // The page stands at its start with the earlier entries over what was on it.
    document.documentElement.scrollTop = 0
    await user.click(screen.getByRole('button', { name: 'Show the 4 earlier entries' }))
    expect(await screen.findByRole('button', { name: 'To the newest' })).toBeInTheDocument()
    entries = [...entries, { kind: 'reply', id: 'c-9', at: hours(0), text: 'A new reply', inReplyTo: [] }]
    await refreshQueries(['conversations'])
    expect(await screen.findByRole('button', { name: 'New reply' })).toBeInTheDocument()
    expect(document.documentElement.scrollTop).toBe(0)
  })

  it('draws each chat with its own thread as the page goes from one to another, so that a short chat after a long one shows its entries', async () => {
    const long = { ...sample, entries: written(30) }
    const short = { ...sample, talkWith: 'swe-1', label: 'SWE 1', entries: written(3) }
    const node = createTestNode({ conversations: true, conversationAnswers: { conversations: [long, short] } })
    const { history } = renderApp({ path: PATH, node, enrolled: true })
    const thread = (label: string) => screen.findByRole('list', { name: `Conversation with ${label}` })
    await thread('Lead')
    // Twice, since what was read before is drawn at once, in the page that stands.
    for (const _turn of [1, 2]) {
      act(() => void history.push('/talk/acme/app/swe-1'))
      expect(within(await thread('SWE 1')).getAllByRole('listitem')).toHaveLength(3)
      expect(screen.queryByRole('button', { name: /earlier entries|^New reply$|^To the newest$/ })).not.toBeInTheDocument()
      act(() => void history.push(PATH))
      expect(within(await thread('Lead')).getAllByRole('listitem')).toHaveLength(8)
    }
  })

  it('keeps the newest entry in view while the thread grows after it was drawn, until the owner takes the page into their own hands', async () => {
    Object.defineProperty(document.documentElement, 'scrollHeight', { configurable: true, value: 4000 })
    let grew: () => void = () => undefined
    const observe = vi.fn()
    class Watching {
      constructor(callback: () => void) {
        grew = callback
      }
      observe = observe
      disconnect = vi.fn()
    }
    vi.stubGlobal('ResizeObserver', Watching)
    const { node, client } = answering(() => ({ ...sample, entries: written(3) }))
    renderApp({ path: PATH, node, client, enrolled: true })
    await screen.findByText('Message 3')
    await waitFor(() => expect(document.documentElement.scrollTop).toBe(4000))
    expect(observe).toHaveBeenCalledWith(document.querySelector('.talk-chat'))
    // A reply is drawn late and the page grows: the newest entry is brought back into view.
    document.documentElement.scrollTop = 3800
    grew()
    expect(document.documentElement.scrollTop).toBe(4000)
    // The owner scrolls: from then on the page is theirs.
    window.dispatchEvent(new Event('wheel'))
    document.documentElement.scrollTop = 1000
    grew()
    expect(document.documentElement.scrollTop).toBe(1000)
    vi.unstubAllGlobals()
    delete (document.documentElement as { scrollHeight?: number }).scrollHeight
  })

  it('does not go to the bottom of a conversation the node has not read yet, and says an agent that is running is not stopped', async () => {
    Object.defineProperty(document.documentElement, 'scrollHeight', { configurable: true, value: 4000 })
    document.documentElement.scrollTop = 0
    const { readAt: _readAt, ...unread } = sample
    const { node, client } = answering(() => ({ ...unread, state: 'working', entries: [] }))
    renderApp({ path: PATH, node, client, enrolled: true })
    expect(await screen.findByText('Reading the conversation…')).toBeInTheDocument()
    await act(async () => new Promise((resolve) => setTimeout(resolve, 50)))
    expect(document.documentElement.scrollTop).toBe(0)
    expect(screen.queryByText('Lead is not running')).not.toBeInTheDocument()
    delete (document.documentElement as { scrollHeight?: number }).scrollHeight
  })

  it('says it waits for the agent’s reply, only while the node says a reply is awaited', async () => {
    const waiting = answering(() => ({ ...sample, isAwaitingReply: true, entries: written(1) }))
    const { unmount } = renderApp({ path: PATH, node: waiting.node, client: waiting.client, enrolled: true })
    expect(await screen.findByText('Waiting for a reply')).toBeInTheDocument()
    unmount()
    const quiet = answering(() => ({ ...sample, isAwaitingReply: false, entries: written(1) }))
    renderApp({ path: PATH, node: quiet.node, client: quiet.client, enrolled: true })
    await screen.findByText('Message 1')
    expect(screen.queryByText('Waiting for a reply')).not.toBeInTheDocument()
  })

  it('follows the line that says a reply is awaited, which comes under the last entry', async () => {
    Object.defineProperty(document.documentElement, 'scrollHeight', { configurable: true, value: 4000 })
    onTestFinished(() => {
      delete (document.documentElement as { scrollHeight?: number }).scrollHeight
    })
    let isAwaitingReply = false
    const { node, client } = answering(() => ({ ...sample, isAwaitingReply, entries: written(3) }))
    renderApp({ path: PATH, node, client, enrolled: true })
    await screen.findByText('Message 3')
    await waitFor(() => expect(document.documentElement.scrollTop).toBe(4000))
    // The page grew under an owner who did not scroll.
    document.documentElement.scrollTop = 3900
    isAwaitingReply = true
    await refreshQueries(['conversations'])
    await screen.findByText('Waiting for a reply')
    await waitFor(() => expect(document.documentElement.scrollTop).toBe(4000))
  })

  it('says when a message waits for an agent that is not running that it expires after an hour, and says nothing of it for a running one', async () => {
    const queued = { kind: 'message', id: 'a0b1c2d3e4f5061728394a5b6c7d8e9f', at: hours(1), text: 'Waiting one', state: 'queued' }
    const away = answering(() => ({ ...sample, state: 'away', entries: [queued] }))
    const { unmount } = renderApp({ path: PATH, node: away.node, client: away.client, enrolled: true })
    expect((await screen.findByText('Waiting one')).closest('li')).toHaveTextContent('It is delivered when the agent starts. If the agent does not start within an hour, it is not delivered.')
    unmount()
    const running = answering(() => ({ ...sample, state: 'working', entries: [queued] }))
    renderApp({ path: PATH, node: running.node, client: running.client, enrolled: true })
    const line = (await screen.findByText('Waiting one')).closest('li')
    expect(line).not.toHaveTextContent('Waiting for Lead')
    expect(line).toHaveTextContent('Delivery has not been confirmed yet.')
    expect(line).not.toHaveTextContent('expires')
  })

  it('names the part of the way that is silent: the team’s node before the agent, whatever state the agent was last read in', async () => {
    const queued = { kind: 'message', id: 'a0b1c2d3e4f5061728394a5b6c7d8e9f', at: hours(1), text: 'Waiting one', state: 'queued' }
    const said = async (state: string, part?: string): Promise<string | null | undefined> => {
      const waitsOn = part === undefined ? {} : { waitsOn: { part, since: hours(1) } }
      const { node, client } = answering(() => ({ ...sample, state, entries: [{ ...queued, ...waitsOn }] }))
      const { unmount } = renderApp({ path: PATH, node, client, enrolled: true })
      const line = (await screen.findByText('Waiting one')).closest('li') as HTMLElement
      const told = within(line).getByRole('dialog', { hidden: true }).textContent
      unmount()
      return told
    }
    const silent = 'Checking deliveryThe team’s node has not answered yet.'
    expect(await said('away', 'teamNode')).toContain(silent)
    expect(await said('working', 'teamNode')).toContain(silent)
    expect(await said('away', 'agent')).toContain('Waiting for LeadIt is delivered when the agent starts.')
    const today = 'Checking deliveryDelivery has not been confirmed yet.'
    for (const part of ['agent', 'satellite', undefined]) expect(await said('working', part), part).toContain(today)
  })

  it('draws a message that is not taken yet paler, with its one ⓘ beside it, and a taken one with neither', async () => {
    const queued = { kind: 'message', id: 'a0b1c2d3e4f5061728394a5b6c7d8e9f', at: hours(1), text: 'Waiting one', state: 'queued' }
    const { node, client } = answering(() => ({ ...sample, entries: [...written(1), queued] }))
    renderApp({ path: PATH, node, client, enrolled: true })
    const waiting = (await screen.findByText('Waiting one')).closest('li') as HTMLElement
    expect(waiting.querySelector('[data-slot="own-words"]')).toHaveAttribute('data-waiting', 'queued')
    expect(within(waiting).getByRole('dialog', { hidden: true }).querySelector('strong')).toHaveTextContent('Checking delivery')
    expect(within(waiting).getAllByRole('button').map((mark) => mark.getAttribute('aria-label'))).toEqual(['Checking delivery Details'])
    const taken = screen.getByText('Message 1').closest('li') as HTMLElement
    expect(taken.querySelector('[data-slot="own-words"]')).not.toHaveAttribute('data-waiting')
    expect(within(taken).queryByRole('button')).not.toBeInTheDocument()
  })

  it('says the time over the first entry and after a pause, and to a screen reader for every entry', async () => {
    const at = (minutes: number) => new Date(Date.now() - minutes * 60_000).toISOString()
    const entries = [200, 190, 60].map((minutes, index) => ({ kind: 'message', id: index.toString(16).padStart(32, '0'), at: at(minutes), text: `Message ${index + 1}`, state: 'delivered' }))
    const { node, client } = answering(() => ({ ...sample, entries }))
    renderApp({ path: PATH, node, client, enrolled: true })
    const items = within(await screen.findByRole('list', { name: 'Conversation with Lead' })).getAllByRole('listitem')
    expect(items.map((item) => item.querySelector('.talk-pause') !== null)).toEqual([true, false, true])
    expect(items.map((item) => [...item.querySelectorAll('time')].map((time) => time.dateTime))).toEqual(entries.map((entry) => [entry.at]))
  })

  it('says it in Japanese with each sentence ended by its own stop, and the head and the notice use one word for a stopped agent', async () => {
    const queued = { kind: 'message', id: 'a0b1c2d3e4f5061728394a5b6c7d8e9f', at: hours(1), text: '待っています', state: 'queued' }
    const { node, client } = answering(() => ({ ...sample, state: 'away', entries: [queued] }))
    renderApp({ path: PATH, node, client, enrolled: true, locale: 'ja' })
    const line = (await screen.findByText('待っています')).closest('li')?.querySelector('.talk-status')
    expect(line).toHaveTextContent('相手が起動すると届きます。1時間以内に起動しなければ、届きません。')
    expect(line?.textContent).not.toMatch(/\. /)
    // The state in the head and the notice over the box are one word.
    expect(document.querySelector('.talk-head .talk-state')).toHaveTextContent('起動していません')
    // The notice reads as the owner worded it: the title and the body together, each sentence with its stop.
    expect(document.querySelector('.talk-away')).toHaveTextContent(/^Leadは起動していません ?1時間以内に起動しなければ、メッセージは届きません。$/)
  })

  it('puts the box to write in the dock at the foot of the page, after the thread, with the keys it sends by', async () => {
    const { node, client } = answering(() => ({ ...sample, entries: written(2) }))
    renderApp({ path: PATH, node, client, enrolled: true })
    const thread = await screen.findByRole('list', { name: 'Conversation with Lead' })
    const dock = document.querySelector('.talk-dock') as HTMLElement
    expect(dock).not.toBeNull()
    expect(thread.compareDocumentPosition(dock) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    expect(await within(dock).findByRole('textbox', { name: 'Message to Lead' })).toHaveAttribute('placeholder', 'Message to Lead')
  })

  it('names the agent in the head, and links to the org screen of its team', async () => {
    const { node, client } = answering(() => ({ ...sample, entries: written(1) }))
    renderApp({ path: PATH, node, client, enrolled: true })
    const link = await screen.findByRole('link', { name: 'See in the org' })
    expect(link).toHaveAttribute('href', '/org/acme/app')
  })
})
