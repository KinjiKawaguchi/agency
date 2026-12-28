import listSample from '../../../../../testdata/conversation-list.sample.json' with { type: 'json' }
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { currentQueryClient, renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { en } from '@/i18n/en'
import { ja } from '@/i18n/ja'

const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })
const pathOf = (request: Request): string => new URL(request.url, 'http://mock.local').pathname
const isSearch = (request: Request): boolean => request.method === 'POST' && pathOf(request) === '/api/conversations/search'
const isMark = (request: Request): boolean => request.method === 'POST' && pathOf(request).endsWith('/read')
const complete = { ...listSample, unavailable: [] }
const withNode = (options: object, around?: (request: Request, handle: (request: Request) => Promise<Response>) => Promise<Response>) => {
  const node = createTestNode({ conversations: true, ...options })
  const seen: Array<{ path: string; method: string; url: string; body: string }> = []
  const client = createApiClient(async (request) => {
    seen.push({ path: pathOf(request), method: request.method, url: request.url, body: request.method === 'POST' ? await request.clone().text() : '' })
    return around === undefined ? node.handle(request) : around(request, (one) => node.handle(one))
  })
  return { node, client, seen }
}
const rowOf = async (name: string): Promise<HTMLElement> => (await screen.findByRole('link', { name: `Open the conversation with ${name}` })).closest('li') as HTMLElement
const rowNames = (): string[] => within(screen.getByRole('list', { name: 'Agents' })).getAllByRole('listitem').map((row) => row.querySelector('.talk-name')?.textContent ?? '')

describe('searching the talk list', () => {
  const search = async (user: ReturnType<typeof userEvent.setup>, words: string): Promise<void> => {
    await user.click(await screen.findByRole('button', { name: 'Search' }))
    await user.type(screen.getByRole('searchbox'), words)
  }

  it('asks the node, after a pause, for what was typed, and shows the agents it answers with the line around the match and when that was', async () => {
    const user = userEvent.setup()
    const { node, client, seen } = withNode({ conversationSearch: true })
    renderApp({ path: '/talk', node, client, enrolled: true })
    await search(user, 'sign-in')
    await waitFor(() => expect(rowNames()).toEqual(['Lead']))
    const calls = seen.filter((one) => one.path === '/api/conversations/search')
    expect(calls).toHaveLength(1)
    expect(JSON.parse(calls[0]?.body ?? '{}')).toEqual({ q: 'sign-in' })
    const row = await rowOf('Lead')
    // The newest entry that holds the words is Lead's reply, and its own line and kind are the row's, so that an old hit never reads as the last message.
    expect(row.querySelector('.talk-hit')).toHaveTextContent('The sign-in page is in review (app#12).')
    expect(row.querySelector('.talk-last')).toHaveTextContent(/^It replied /)
    expect(row).not.toHaveTextContent('Done: the fix is in the next build.')
  })

  it('says what it searches in the hint, with the names, teams and messages', async () => {
    const user = userEvent.setup()
    const { node, client } = withNode({ conversationSearch: true })
    renderApp({ path: '/talk', node, client, enrolled: true })
    await user.click(await screen.findByRole('button', { name: 'Search' }))
    const field = screen.getByRole('searchbox')
    expect(field).toHaveAttribute('placeholder', 'Names, teams and messages')
    expect(field).toHaveAttribute('maxlength', '100')
  })

  it('keeps the filter of names and teams on this side, with its own hint, on a node that does not search', async () => {
    const user = userEvent.setup()
    const { node, client, seen } = withNode({})
    renderApp({ path: '/talk', node, client, enrolled: true })
    await user.click(await screen.findByRole('button', { name: 'Search' }))
    expect(screen.getByRole('searchbox')).toHaveAttribute('placeholder', 'Names and teams')
    await user.type(screen.getByRole('searchbox'), 'design')
    expect(rowNames()).toEqual(['Designer'])
    await act(async () => new Promise((resolve) => setTimeout(resolve, 450)))
    expect(seen.some((one) => one.path === '/api/conversations/search')).toBe(false)
  })

  it('sends one call for the words as they stand after the pause, and none for white space or for what is emptied, which shows the list as it was read', async () => {
    const user = userEvent.setup()
    const { node, client, seen } = withNode({ conversationSearch: true })
    renderApp({ path: '/talk', node, client, enrolled: true })
    await search(user, '   ')
    await act(async () => new Promise((resolve) => setTimeout(resolve, 450)))
    expect(seen.filter((one) => isSearchPath(one.path))).toHaveLength(0)
    await user.clear(screen.getByRole('searchbox'))
    await user.type(screen.getByRole('searchbox'), 'sign-in')
    await waitFor(() => expect(rowNames()).toEqual(['Lead']))
    const asked = seen.filter((one) => isSearchPath(one.path)).length
    expect(asked).toBe(1)
    await user.clear(screen.getByRole('searchbox'))
    await waitFor(() => expect(rowNames()).toEqual(['Lead', 'SWE 1', 'Designer']))
    await act(async () => new Promise((resolve) => setTimeout(resolve, 450)))
    expect(seen.filter((one) => isSearchPath(one.path))).toHaveLength(asked)
  })

  it('says it is searching while the node has not answered, and keeps the rows that were shown', async () => {
    const user = userEvent.setup()
    let release: () => void = () => undefined
    const gate = new Promise<void>((resolve) => {
      release = resolve
    })
    const { node, client } = withNode({ conversationSearch: true }, async (request, handle) => {
      if (isSearch(request)) await gate
      return handle(request)
    })
    renderApp({ path: '/talk', node, client, enrolled: true })
    await search(user, 'sign-in')
    expect(await screen.findByText('Searching…')).toHaveAttribute('role', 'status')
    expect(rowNames()).toEqual(['Lead', 'SWE 1', 'Designer'])
    release()
    await waitFor(() => expect(rowNames()).toEqual(['Lead']))
    expect(screen.queryByText('Searching…')).not.toBeInTheDocument()
  })

  it('says it is searching as soon as more is typed, and does not take the answer for the words before as the answer for these', async () => {
    const user = userEvent.setup()
    const { node, client } = withNode({ conversationSearch: true })
    renderApp({ path: '/talk', node, client, enrolled: true })
    await search(user, 'sign-in')
    await waitFor(() => expect(rowNames()).toEqual(['Lead']))
    await user.type(screen.getByRole('searchbox'), ' page')
    expect(screen.getByText('Searching…')).toBeInTheDocument()
  })

  it('does not ask the node for more than it takes: 100 characters', async () => {
    const { node, client, seen } = withNode({ conversationSearch: true })
    renderApp({ path: '/talk', node, client, enrolled: true })
    const user = userEvent.setup()
    await user.click(await screen.findByRole('button', { name: 'Search' }))
    fireEvent.change(screen.getByRole('searchbox'), { target: { value: 'x'.repeat(101) } })
    await act(async () => new Promise((resolve) => setTimeout(resolve, 450)))
    expect(seen.filter((one) => isSearchPath(one.path))).toHaveLength(0)
    fireEvent.change(screen.getByRole('searchbox'), { target: { value: 'x'.repeat(100) } })
    await waitFor(() => expect(seen.filter((one) => isSearchPath(one.path))).toHaveLength(1))
  })

  it('says it is searching, and not that nothing matches, when more is typed after a search that matched nothing', async () => {
    const user = userEvent.setup()
    const { node, client } = withNode({ conversationSearch: true })
    renderApp({ path: '/talk', node, client, enrolled: true })
    await search(user, 'zzz')
    expect(await screen.findByText('No agent matches.')).toBeInTheDocument()
    await user.type(screen.getByRole('searchbox'), 'z')
    expect(screen.getByText('Searching…')).toBeInTheDocument()
    expect(screen.queryByText('No agent matches.')).not.toBeInTheDocument()
  })

  it('keeps a team chosen from the whole list when the answer holds none of its agents: nothing matches there', async () => {
    const user = userEvent.setup()
    const { node, client } = withNode({ conversationSearch: true })
    renderApp({ path: '/talk', node, client, enrolled: true })
    await screen.findByRole('list', { name: 'Agents' })
    await user.click(screen.getByRole('button', { name: 'Filter' }))
    await user.click(within(screen.getByRole('group', { name: 'Teams' })).getByRole('button', { name: 'Web' }))
    await user.click(screen.getByRole('button', { name: 'Search' }))
    await user.type(screen.getByRole('searchbox'), 'sign-in')
    expect(await screen.findByText('No agent matches.')).toBeInTheDocument()
  })

  it('says no agent matches only after a search that was answered with none', async () => {
    const user = userEvent.setup()
    const { node, client } = withNode({ conversationSearch: true })
    renderApp({ path: '/talk', node, client, enrolled: true })
    await search(user, 'nothing like this anywhere')
    expect(await screen.findByText('No agent matches.')).toBeInTheDocument()
  })

  it('says why the search failed, in the words of the app, and that the rows below are the list from before, and keeps that list; the words typed are not in it', async () => {
    const user = userEvent.setup()
    let isDown = true
    const { node, client } = withNode({ conversationSearch: true }, async (request, handle) => (isSearch(request) && isDown ? json({ error: 'The index is being rebuilt.' }, 500) : handle(request)))
    renderApp({ path: '/talk', node, client, enrolled: true })
    await search(user, 'sign-in')
    const failure = await screen.findByRole('alert')
    expect(failure).toHaveTextContent('The search could not be run: The node could not answer just now. Try again in a moment. Below is the list from before the search.')
    expect(failure).not.toHaveTextContent(/sign-in/)
    expect(rowNames()).toEqual(['Lead', 'SWE 1', 'Designer'])
    isDown = false
    await user.click(within(failure).getByRole('button', { name: 'Read again' }))
    await waitFor(() => expect(rowNames()).toEqual(['Lead']))
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })

  it('says why a failed search failed in Japanese, with the list from before', async () => {
    const user = userEvent.setup()
    const { node, client } = withNode({ conversationSearch: true }, async (request, handle) => (isSearch(request) ? json({ error: '索引を作り直しています。' }, 500) : handle(request)))
    renderApp({ path: '/talk', node, client, enrolled: true, locale: 'ja' })
    await user.click(await screen.findByRole('button', { name: '検索' }))
    await user.type(screen.getByRole('searchbox'), 'sign')
    expect(await screen.findByRole('alert')).toHaveTextContent('検索できませんでした: ノードがいま、答えを返せませんでした。少し待って、もう一度試してください。 下は検索前の一覧です。')
  })

  it('takes a 404 of the search route as a node without the search: names and teams are filtered on this side, with no failure', async () => {
    const user = userEvent.setup()
    const { node, client } = withNode({ conversationSearch: true }, async (request, handle) => (isSearch(request) ? json({ error: 'Not found.' }, 404) : handle(request)))
    renderApp({ path: '/talk', node, client, enrolled: true })
    await user.click(await screen.findByRole('button', { name: 'Search' }))
    await user.type(screen.getByRole('searchbox'), 'design')
    await waitFor(() => expect(screen.getByRole('searchbox')).toHaveAttribute('placeholder', 'Names and teams'))
    expect(rowNames()).toEqual(['Designer'])
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    expect(screen.queryByText(/could not be run|not supported/i)).not.toBeInTheDocument()
  })

  it('keeps one line for what the search says, from the first letter, so that the rows do not move when it speaks', async () => {
    const user = userEvent.setup()
    let release: () => void = () => undefined
    const gate = new Promise<void>((resolve) => {
      release = resolve
    })
    const { node, client } = withNode({ conversationSearch: true }, async (request, handle) => {
      if (isSearch(request)) await gate
      return handle(request)
    })
    renderApp({ path: '/talk', node, client, enrolled: true })
    await user.click(await screen.findByRole('button', { name: 'Search' }))
    expect(document.querySelector('.talk-search-line')).toBeNull()
    await user.type(screen.getByRole('searchbox'), 's')
    const line = document.querySelector('.talk-search-line') as HTMLElement
    expect(line).not.toBeNull()
    const list = screen.getByRole('list', { name: 'Agents' })
    const beforeList = line.nextElementSibling
    expect(await within(line).findByRole('status')).toHaveTextContent('Searching…')
    expect(beforeList).toBe(list)
    release()
    await waitFor(() => expect(within(line).queryByRole('status')).toBeNull())
    expect(document.querySelector('.talk-search-line')).toBe(line)
    expect(line.nextElementSibling).toBe(list)
  })

  it('has no field to search in until the list has been answered, and none when it holds no agent', async () => {
    const waiting = withNode({ conversationSearch: true }, async (request, handle) => (pathOf(request) === '/api/conversations' ? new Promise<Response>(() => undefined) : handle(request)))
    const first = renderApp({ path: '/talk', node: waiting.node, client: waiting.client, enrolled: true })
    await act(async () => new Promise((resolve) => setTimeout(resolve, 200)))
    expect(document.querySelector('.talk-split')).not.toBeNull()
    expect(screen.queryByRole('button', { name: 'Search' })).not.toBeInTheDocument()
    first.unmount()
    const failed = withNode({ conversationSearch: true }, async (request, handle) => (pathOf(request) === '/api/conversations' ? json({ error: 'The list is not there.' }, 400) : handle(request)))
    const second = renderApp({ path: '/talk', node: failed.node, client: failed.client, enrolled: true })
    await screen.findByRole('alert')
    expect(screen.queryByRole('button', { name: 'Search' })).not.toBeInTheDocument()
    second.unmount()
    const none = withNode({ conversationSearch: true, conversationAnswers: { list: { agents: [], unavailable: [] } } })
    renderApp({ path: '/talk', node: none.node, client: none.client, enrolled: true })
    await screen.findByText(en.talk.empty)
    expect(screen.queryByRole('button', { name: 'Search' })).not.toBeInTheDocument()
  })

  it('counts the agents the node answered with, and still says that a team could not be read when the list was partly read', async () => {
    const user = userEvent.setup()
    const { node, client } = withNode({ conversationSearch: true })
    renderApp({ path: '/talk', node, client, enrolled: true })
    await search(user, 'sign-in')
    await waitFor(() => expect(rowNames()).toEqual(['Lead']))
    expect(document.querySelector('.talk-counts li')).toHaveTextContent(en.talk.head.agents(1, '1'))
    expect(document.querySelector('.talk-missing')).toHaveTextContent(en.talk.teamsMissing)
  })

  it('narrows the answer by the teams chosen, and the words are never in the address or in what the browser keeps', async () => {
    const user = userEvent.setup()
    const { node, client } = withNode({ conversationSearch: true })
    const { history } = renderApp({ path: '/talk', node, client, enrolled: true })
    await search(user, 'a')
    await waitFor(() => expect(rowNames().length).toBeGreaterThan(0))
    await user.click(screen.getByRole('button', { name: 'Filter' }))
    await user.click(within(screen.getByRole('group', { name: 'Teams' })).getByRole('button', { name: 'Web' }))
    expect(rowNames()).toEqual(['Designer'])
    expect(history.location.search).not.toContain('a')
    expect(history.location.href).not.toMatch(/search|q=/)
    expect(JSON.stringify({ ...window.localStorage })).not.toContain('"a"')
    expect(Object.values({ ...window.sessionStorage }).join(' ')).not.toMatch(/\bq\b/)
  })

  it('says it in Japanese', async () => {
    const user = userEvent.setup()
    const { node, client } = withNode({ conversationSearch: true })
    renderApp({ path: '/talk', node, client, enrolled: true, locale: 'ja' })
    await user.click(await screen.findByRole('button', { name: '検索' }))
    expect(screen.getByRole('searchbox')).toHaveAttribute('placeholder', '名前、チーム、メッセージ')
  })
})

const isSearchPath = (path: string): boolean => path === '/api/conversations/search'

describe('the count of replies not read', () => {
  it('shows the node’s number in the row, named as the inbox names it, and nothing for 0 or for a node that gives none', async () => {
    const { node, client } = withNode({ conversationUnread: true, unreadCounts: { lead: 2, 'swe-1': 1 } })
    renderApp({ path: '/talk', node, client, enrolled: true })
    expect(await (await rowOf('Lead')).querySelector('.talk-unread')).toHaveTextContent(en.desk.inbox.card.newReplies(2))
    expect((await rowOf('SWE 1')).querySelector('.talk-unread')).toHaveTextContent(en.desk.inbox.card.newReplies(1))
    expect((await rowOf('Designer')).querySelector('.talk-unread')).toBeNull()
  })

  it('draws no count where the node gave none, which is not 0', async () => {
    const { node, client } = withNode({})
    renderApp({ path: '/talk', node, client, enrolled: true })
    expect((await rowOf('Lead')).querySelector('.talk-unread')).toBeNull()
    expect(document.querySelector('.talk-counts .talk-dot')).toBeNull()
  })

  it('does not total them in the head when one row has no count, although every team was read', async () => {
    const [first, ...others] = complete.agents
    const list = { ...complete, agents: [{ ...first, unread: 2 }, ...others] }
    const { node, client } = withNode({ conversationAnswers: { list } })
    renderApp({ path: '/talk', node, client, enrolled: true })
    await rowOf('Lead')
    expect(document.querySelector('.talk-counts')?.textContent).not.toContain('new repl')
    expect((await rowOf('Lead')).querySelector('.talk-unread')).not.toBeNull()
  })

  it('draws 99+ above 99 in the row, and keeps the exact number in its name and its title', async () => {
    const { node, client } = withNode({ conversationUnread: true, unreadCounts: { lead: 128, 'swe-1': 99, designer: 100 }, conversationAnswers: { list: complete } })
    renderApp({ path: '/talk', node, client, enrolled: true })
    const shownIn = async (name: string): Promise<string> => ((await rowOf(name)).querySelector('.talk-unread span[aria-hidden="true"]') as HTMLElement).textContent ?? ''
    expect(await shownIn('Lead')).toBe('99+')
    expect(await shownIn('Designer')).toBe('99+')
    expect(await shownIn('SWE 1')).toBe('99')
    const lead = (await rowOf('Lead')).querySelector('.talk-unread') as HTMLElement
    expect(lead).toHaveTextContent(en.desk.inbox.card.newReplies(128))
    expect(lead).toHaveAttribute('title', en.desk.inbox.card.newReplies(128))
  })

  it('totals the whole list in the head, not what a search or a chosen team leaves', async () => {
    const user = userEvent.setup()
    const { node, client } = withNode({ conversationSearch: true, conversationUnread: true, unreadCounts: { lead: 2, 'swe-1': 1 }, conversationAnswers: { list: complete } })
    renderApp({ path: '/talk', node, client, enrolled: true })
    await rowOf('Lead')
    expect(document.querySelector('.talk-counts')).toHaveTextContent(en.desk.inbox.card.newReplies(3))
    await user.click(screen.getByRole('button', { name: 'Search' }))
    await user.type(screen.getByRole('searchbox'), 'sign-in')
    await waitFor(() => expect(rowNames()).toEqual(['Lead']))
    expect(document.querySelector('.talk-counts')).toHaveTextContent(en.desk.inbox.card.newReplies(3))
  })

  it('names the count in Japanese with the inbox’s words', async () => {
    const { node, client } = withNode({ conversationUnread: true, unreadCounts: { lead: 3 } })
    renderApp({ path: '/talk', node, client, enrolled: true, locale: 'ja' })
    const row = (await screen.findByRole('link', { name: 'Leadとのチャットを開く' })).closest('li') as HTMLElement
    expect(row.querySelector('.talk-unread')).toHaveTextContent(ja.desk.inbox.card.newReplies(3))
  })

  it('totals them in the head only when every row has one and every team was read, and never as 0', async () => {
    const some = withNode({ conversationUnread: true, unreadCounts: { lead: 2, 'swe-1': 1 }, conversationAnswers: { list: complete } })
    const { unmount } = renderApp({ path: '/talk', node: some.node, client: some.client, enrolled: true })
    await rowOf('Lead')
    expect(document.querySelector('.talk-counts')).toHaveTextContent('3')
    expect(document.querySelector('.talk-counts')?.textContent).toContain(en.desk.inbox.card.newReplies(3))
    unmount()
    const lowerBound = withNode({ conversationUnread: true, unreadCounts: { lead: 2, 'swe-1': 1 } })
    const second = renderApp({ path: '/talk', node: lowerBound.node, client: lowerBound.client, enrolled: true })
    await rowOf('Lead')
    // A team could not be read: what is counted is a lower bound, which does not look like the number.
    expect(document.querySelector('.talk-counts')?.textContent).not.toContain('new replies')
    second.unmount()
    const none = withNode({ conversationUnread: true, conversationAnswers: { list: complete } })
    renderApp({ path: '/talk', node: none.node, client: none.client, enrolled: true })
    await rowOf('Lead')
    expect(document.querySelector('.talk-counts')?.textContent).not.toContain('new repl')
  })
})

describe('the read mark', () => {
  /** The count the list holds for an agent, as the node last gave it. */
  const unreadOf = (talkWith: string): number | undefined => (currentQueryClient().getQueryData(['conversations']) as { agents: Array<{ talkWith: string; unread?: number }> } | undefined)?.agents.find((one) => one.talkWith === talkWith)?.unread
  const open = (options: object = {}, around?: Parameters<typeof withNode>[1]) => {
    const made = withNode({ conversationUnread: true, unreadCounts: { lead: 1 }, conversationAnswers: { list: complete }, ...options }, around)
    return { ...made, rendered: renderApp({ path: '/talk/acme/app/lead', node: made.node, client: made.client, enrolled: true }) }
  }

  it('moves to the newest entry once it has been on the screen, and the count in the list is the node’s answer', async () => {
    const { seen } = open()
    await screen.findByRole('heading', { level: 1, name: 'Lead' })
    await waitFor(() => expect(seen.filter((one) => one.path.endsWith('/read'))).toHaveLength(1))
    const mark = seen.find((one) => one.path.endsWith('/read'))
    expect(mark?.path).toBe('/api/orgs/acme/teams/app/conversations/lead/read')
    expect(JSON.parse(mark?.body ?? '{}')).toEqual({ through: '0123456789abcdef0123456789abcdef' })
    await waitFor(() => expect(unreadOf('lead')).toBe(0))
  })

  it('sends it once for each newest entry, not again while the page stays', async () => {
    const { seen } = open()
    await screen.findByRole('heading', { level: 1, name: 'Lead' })
    await waitFor(() => expect(seen.filter((one) => one.path.endsWith('/read'))).toHaveLength(1))
    await act(async () => new Promise((resolve) => setTimeout(resolve, 300)))
    expect(seen.filter((one) => one.path.endsWith('/read'))).toHaveLength(1)
  })

  it('sends nothing, and draws no count, on a node that does not list conversationUnread', async () => {
    const made = withNode({ conversationAnswers: { list: complete } })
    renderApp({ path: '/talk/acme/app/lead', node: made.node, client: made.client, enrolled: true })
    await screen.findByRole('heading', { level: 1, name: 'Lead' })
    await act(async () => new Promise((resolve) => setTimeout(resolve, 300)))
    expect(made.seen.some((one) => one.path.endsWith('/read'))).toBe(false)
  })

  it('stops for good when the node refuses it (403), and says nothing of it', async () => {
    const made = open({}, async (request, handle) => (isMark(request) ? json({ error: 'Not for a hosted member.' }, 403) : handle(request)))
    await screen.findByRole('heading', { level: 1, name: 'Lead' })
    await waitFor(() => expect(made.seen.filter((one) => one.path.endsWith('/read'))).toHaveLength(1))
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    made.rendered.history.push('/talk')
    made.rendered.history.push('/talk/acme/app/lead')
    await act(async () => new Promise((resolve) => setTimeout(resolve, 300)))
    expect(made.seen.filter((one) => one.path.endsWith('/read'))).toHaveLength(1)
  })

  it('lets an entry the node does not hold go (404) and says nothing', async () => {
    const made = open({}, async (request, handle) => (isMark(request) ? json({ error: 'No such entry.' }, 404) : handle(request)))
    await screen.findByRole('heading', { level: 1, name: 'Lead' })
    await waitFor(() => expect(made.seen.filter((one) => one.path.endsWith('/read'))).toHaveLength(1))
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })

  it('is silent when the call fails otherwise, and the count stays as the node gave it', async () => {
    const made = open({}, async (request, handle) => (isMark(request) ? json({ error: 'down' }, 500) : handle(request)))
    await screen.findByRole('heading', { level: 1, name: 'Lead' })
    await waitFor(() => expect(made.seen.filter((one) => one.path.endsWith('/read'))).toHaveLength(1))
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    expect(unreadOf('lead')).toBe(1)
  })

  /** The page hidden and shown again: what makes the mark look at the conversation anew. */
  const hideAndShow = async (): Promise<void> => {
    const state = vi.spyOn(document, 'visibilityState', 'get').mockReturnValue('hidden')
    act(() => void document.dispatchEvent(new Event('visibilitychange')))
    state.mockRestore()
    act(() => void document.dispatchEvent(new Event('visibilitychange')))
    await act(async () => new Promise((resolve) => setTimeout(resolve, 150)))
  }
  const marks = (made: { seen: Array<{ path: string }> }): number => made.seen.filter((one) => one.path.endsWith('/read')).length

  it('does not send the mark again for the same newest entry when the page is hidden and shown', async () => {
    const made = open()
    await screen.findByRole('heading', { level: 1, name: 'Lead' })
    await waitFor(() => expect(marks(made)).toBe(1))
    await hideAndShow()
    expect(marks(made)).toBe(1)
  })

  it('tries again when the page is shown again after a failure of the call, and not after an entry the node does not hold', async () => {
    const failing = open({}, async (request, handle) => (isMark(request) ? json({ error: 'down' }, 500) : handle(request)))
    await screen.findByRole('heading', { level: 1, name: 'Lead' })
    await waitFor(() => expect(marks(failing)).toBe(1))
    await hideAndShow()
    await waitFor(() => expect(marks(failing)).toBe(2))
  })

  it('does not try an entry the node does not hold again when the page is shown again', async () => {
    const made = open({}, async (request, handle) => (isMark(request) ? json({ error: 'No such entry.' }, 404) : handle(request)))
    await screen.findByRole('heading', { level: 1, name: 'Lead' })
    await waitFor(() => expect(marks(made)).toBe(1))
    await hideAndShow()
    expect(marks(made)).toBe(1)
  })

  it('does not send the mark again, once refused, in the conversation opened next', async () => {
    const made = open({}, async (request, handle) => (isMark(request) ? json({ error: 'Not for a hosted member.' }, 403) : handle(request)))
    await screen.findByRole('heading', { level: 1, name: 'Lead' })
    await waitFor(() => expect(marks(made)).toBe(1))
    act(() => made.rendered.history.push('/talk'))
    await waitFor(() => expect(made.rendered.history.location.pathname).toBe('/talk'))
    act(() => made.rendered.history.push('/talk/acme/app/lead'))
    await screen.findByRole('heading', { level: 1, name: 'Lead' })
    await act(async () => new Promise((resolve) => setTimeout(resolve, 300)))
    expect(marks(made)).toBe(1)
  })

  it('keeps the refusal for the whole of the page’s life, not for the minutes a cached answer lives', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'], shouldAdvanceTime: true })
    try {
      const made = open({}, async (request, handle) => (isMark(request) ? json({ error: 'Not for a hosted member.' }, 403) : handle(request)))
      await screen.findByRole('heading', { level: 1, name: 'Lead' })
      await waitFor(() => expect(marks(made)).toBe(1))
      // Longer than the time an entry that nothing watches stays in the client's cache.
      await act(async () => void (await vi.advanceTimersByTimeAsync(10 * 60_000)))
      act(() => made.rendered.history.push('/talk'))
      await waitFor(() => expect(made.rendered.history.location.pathname).toBe('/talk'))
      act(() => made.rendered.history.push('/talk/acme/app/lead'))
      await screen.findByRole('heading', { level: 1, name: 'Lead' })
      await act(async () => void (await vi.advanceTimersByTimeAsync(1000)))
      expect(marks(made)).toBe(1)
    } finally {
      vi.useRealTimers()
    }
  })

  it('puts the node’s count in the row of the conversation that was marked, and no other', async () => {
    open({ unreadCounts: { lead: 1, 'swe-1': 1 } })
    await screen.findByRole('heading', { level: 1, name: 'Lead' })
    await waitFor(() => expect(unreadOf('lead')).toBe(0))
    expect(unreadOf('swe-1')).toBe(1)
  })

  it('waits while the end of the conversation is not on the screen, and while the page is hidden', async () => {
    const observers: Array<(entries: Array<{ isIntersecting: boolean }>) => void> = []
    class Observer {
      constructor(callback: (entries: Array<{ isIntersecting: boolean }>) => void) {
        observers.push(callback)
      }
      observe(): void {}
      disconnect(): void {}
    }
    vi.stubGlobal('IntersectionObserver', Observer)
    try {
      const made = open()
      await screen.findByRole('heading', { level: 1, name: 'Lead' })
      await act(async () => new Promise((resolve) => setTimeout(resolve, 300)))
      expect(made.seen.some((one) => one.path.endsWith('/read'))).toBe(false)
      const hidden = vi.spyOn(document, 'visibilityState', 'get').mockReturnValue('hidden')
      act(() => void document.dispatchEvent(new Event('visibilitychange')))
      act(() => observers.forEach((callback) => callback([{ isIntersecting: true }])))
      await act(async () => new Promise((resolve) => setTimeout(resolve, 200)))
      expect(made.seen.some((one) => one.path.endsWith('/read'))).toBe(false)
      hidden.mockRestore()
      act(() => void document.dispatchEvent(new Event('visibilitychange')))
      await waitFor(() => expect(made.seen.filter((one) => one.path.endsWith('/read'))).toHaveLength(1))
    } finally {
      vi.unstubAllGlobals()
    }
  })

  it('waits for the thread to be drawn: a conversation that is still being read is not seen', async () => {
    let release: () => void = () => undefined
    const gate = new Promise<void>((resolve) => {
      release = resolve
    })
    const made = open({}, async (request, handle) => {
      if (request.method === 'GET' && pathOf(request) === '/api/orgs/acme/teams/app/conversations/lead') await gate
      return handle(request)
    })
    await act(async () => new Promise((resolve) => setTimeout(resolve, 300)))
    expect(made.seen.some((one) => one.path.endsWith('/read'))).toBe(false)
    expect(document.querySelector('.talk-thread')).toBeNull()
    release()
    await waitFor(() => expect(made.seen.filter((one) => one.path.endsWith('/read'))).toHaveLength(1))
    expect(document.querySelector('.talk-thread')).not.toBeNull()
  })

  it('does not take entries the node holds for seen while the team’s node has not been read: a skeleton is not seen', async () => {
    let isRead = false
    const made = open({}, async (request, handle) => {
      const answer = await handle(request)
      if (request.method !== 'GET' || pathOf(request) !== '/api/orgs/acme/teams/app/conversations/lead' || isRead) return answer
      const { readAt: _readAt, ...body } = (await answer.json()) as { readAt?: string }
      return json(body)
    })
    await act(async () => new Promise((resolve) => setTimeout(resolve, 300)))
    expect(document.querySelector('.talk-thread')).toBeNull()
    expect(made.seen.some((one) => one.path.endsWith('/read'))).toBe(false)
    isRead = true
    await act(async () => void (await currentQueryClient().refetchQueries({ queryKey: ['conversations'] })))
    await waitFor(() => expect(made.seen.filter((one) => one.path.endsWith('/read'))).toHaveLength(1))
  })

  it('is sent only for the open conversation: the rows of the list, with counts, send nothing', async () => {
    const made = withNode({ conversationUnread: true, unreadCounts: { lead: 2, 'swe-1': 1 }, conversationAnswers: { list: complete } })
    renderApp({ path: '/talk', node: made.node, client: made.client, enrolled: true })
    expect(await (await rowOf('Lead')).querySelector('.talk-unread')).not.toBeNull()
    await act(async () => new Promise((resolve) => setTimeout(resolve, 300)))
    expect(made.seen.some((one) => one.path.endsWith('/read'))).toBe(false)
  })
})
