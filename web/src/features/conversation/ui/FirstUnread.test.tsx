import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import sample from '../../../../../testdata/conversation.client.sample.json' with { type: 'json' }
import { createApiClient } from '@/api/client'
import { playPopovers } from '@/test/popovers'
import { refreshQueries, renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

const PATH = '/talk/acme/app/lead'
const entries = Array.from({ length: 14 }, (_, index) => ({
  kind: index === 2 ? 'held' : 'reply', id: String(index), inReplyTo: [], at: sample.readAt, text: `Reply number ${index}`,
}))
const fresh = { ...sample, entries, firstUnread: '2', unread: 12 }
const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })
const thread = () => screen.findByRole('list', { name: 'Conversation with Lead' })
const mark = () => document.querySelector('.talk-new-mark')

function open(read: () => Response | Promise<Response>) {
  const node = createTestNode({ conversations: true, conversationUnread: true })
  const client = createApiClient(async (request) => {
    const path = new URL(request.url, 'http://mock.local').pathname
    return path.endsWith('/conversations/lead') ? read() : node.handle(request)
  })
  return renderApp({ path: PATH, client, node, enrolled: true })
}

describe('the first new reply of this visit', () => {
  it('keeps a card opened while waiting for the thread and removes it when the node later refuses the read', async () => {
    playPopovers()
    let release: () => void = () => undefined
    const pending = new Promise<void>((resolve) => { release = resolve })
    let allowed = true
    open(async () => {
      await pending
      return allowed ? json(fresh) : json({ error: 'No access' }, 403)
    })
    const button = await screen.findByRole('button', { name: 'Lead' })
    await userEvent.click(button)
    const card = await screen.findByRole('dialog', { name: 'Lead' })
    release()
    const list = await thread()
    expect(button).toBeInTheDocument()
    expect(card).toBeVisible()
    allowed = false
    await refreshQueries(['conversations'])
    await waitFor(() => expect(list).not.toBeInTheDocument())
    expect(button).not.toBeInTheDocument()
    expect(screen.queryByRole('dialog', { name: 'Lead' })).toBeNull()
  })

  it('shows an identical answer on a quick return even when the read timestamps match', async () => {
    const clock = vi.spyOn(Date, 'now').mockReturnValue(Date.now())
    try {
      const read = vi.fn(() => json(fresh))
      const { history } = open(read)
      await thread()
      act(() => history.push('/talk'))
      await waitFor(() => expect(mark()).toBeNull())
      const before = read.mock.calls.length
      act(() => history.push(PATH))
      await thread()
      expect(read.mock.calls.length).toBeGreaterThan(before)
      expect(mark()).toHaveTextContent('12 new replies')
    } finally {
      clock.mockRestore()
    }
  })

  it('offers another read when a quick return finds the node down, without showing the previous visit’s marker', async () => {
    let offline = false
    const { history } = open(() => offline ? json({ error: 'Unavailable' }, 503) : json(fresh))
    await thread()
    act(() => history.push('/talk'))
    await waitFor(() => expect(mark()).toBeNull())
    offline = true
    act(() => history.push(PATH))
    const again = await screen.findByRole('button', { name: 'Read again' })
    expect(mark()).toBeNull()
    offline = false
    act(() => again.click())
    await thread()
    expect(mark()).toHaveTextContent('12 new replies')
  })

  it('unfolds a held first reply, keeps the line after the read mark moves and takes a fresh answer on a quick return', async () => {
    let answer = fresh
    const { history } = open(() => json(answer))
    const list = await thread()
    expect(mark()).toHaveTextContent('12 new replies')
    expect(mark()?.closest('li')).toBe((await within(list).findByText('This reply is not shown')).closest('li'))
    answer = { ...fresh, unread: 0 }
    await refreshQueries(['conversations'])
    expect(mark()).toHaveTextContent('12 new replies')
    act(() => history.push('/talk'))
    await waitFor(() => expect(mark()).toBeNull())
    answer = { ...fresh, unread: 3, firstUnread: '11' }
    act(() => history.push(PATH))
    await thread()
    await waitFor(() => expect(mark()).toHaveTextContent('3 new replies'))
    expect(mark()?.closest('li')).toBe((await screen.findByText('Reply number 11')).closest('li'))
  })

  it('does not add a line on a later poll when the first answer had no unread information', async () => {
    let answer = { ...sample, entries }
    open(() => json(answer))
    expect(within(await thread()).getAllByRole('listitem')).toHaveLength(8)
    expect(mark()).toBeNull()
    answer = fresh
    await refreshQueries(['conversations'])
    expect(mark()).toBeNull()
  })

  it('removes the cached thread and the line if a later read is forbidden', async () => {
    let allowed = true
    open(() => allowed ? json(fresh) : json({ error: 'No access' }, 403))
    const list = await thread()
    allowed = false
    await refreshQueries(['conversations'])
    await waitFor(() => expect(list).not.toBeInTheDocument())
    expect(mark()).toBeNull()
  })
})
