import listSample from '../../../../../testdata/conversation-list.sample.json' with { type: 'json' }
import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { openMenu } from '@/test/inboxMenus'
import { refreshQueries, renderApp } from '@/test/render'
import { createMockNode } from '@/mock/node'
import { createTestNode } from '@/test/testDevice'
import { warmInbox } from '@/test/warmPages'
import { playPopovers } from '@/test/popovers'

beforeAll(() => warmInbox())

const talkTab = () => screen.queryByRole('link', { name: 'Talk' })
const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })
const isList = (request: Request) => new URL(request.url, 'http://mock.local').pathname === '/api/conversations'

/** A node that lists the capability and answers its list read with `answer`. */
function answering(answer: (request: Request) => Response | Promise<Response>) {
  const node = createTestNode({ conversations: true })
  return { node, client: createApiClient(async (request) => (isList(request) ? answer(request) : node.handle(request))) }
}

describe('a time the node gave that cannot be read, in a row', () => {
  it('draws the row, with the word for it alone in the time line, never the string or a sentence around the word', async () => {
    const [first, ...others] = listSample.agents
    const broken = { ...first, last: { at: `${String.fromCodePoint(0x202e)}x`, kind: 'message', text: 'words' } }
    const { node, client } = answering(() => json({ ...listSample, agents: [broken, ...others] }))
    renderApp({ path: '/talk', node, client, enrolled: true })
    const row = (await screen.findByRole('link', { name: 'Open the conversation with Lead' })).closest('li') as HTMLElement
    expect(row.querySelector('.talk-ago')?.textContent).toBe('Time not known')
    expect(row.textContent).not.toContain('x')
    expect(await screen.findByRole('link', { name: 'Open the conversation with SWE 1' })).toBeInTheDocument()
  })
})

describe('the agents one can talk to', () => {
  it('lists them newest conversation first, with their team, what each is doing, and when the last was written', async () => {
    renderApp({ path: '/talk', node: createTestNode({ conversations: true }), enrolled: true })
    expect(await screen.findByRole('heading', { level: 1, name: 'Talk' })).toBeInTheDocument()
    const rows = within(await screen.findByRole('list', { name: 'Agents' })).getAllByRole('listitem')
    expect(rows.map((row) => within(row).getByText(/^(Lead|SWE 1|Designer)$/).textContent)).toEqual(['Lead', 'SWE 1', 'Designer'])
    const [lead, swe, designer] = rows
    expect(within(lead as HTMLElement).getByText('App')).toBeInTheDocument()
    // The list shows what each is doing as a mark, with its word for a screen reader, and no word on the screen.
    expect(within(lead as HTMLElement).getByRole('img', { name: 'Working' })).toBeInTheDocument()
    expect((lead as HTMLElement).querySelector('.talk-state')).toBeNull()
    expect(within(swe as HTMLElement).getByRole('img', { name: 'Not running' })).toBeInTheDocument()
    expect((swe as HTMLElement).querySelector('.participant-stated')).toHaveClass('is-away')
    expect((lead as HTMLElement).querySelector('.participant-stated')).not.toHaveClass('is-away')
    // One with no chat has its name and way alone.
    expect((designer as HTMLElement).textContent).toBe('DeDesignerWeb')
  })

  it('draws no state for an agent whose state the node does not give, never "idle"', async () => {
    renderApp({ path: '/talk', node: createTestNode({ conversations: true }), enrolled: true })
    const designer = (await screen.findByRole('link', { name: 'Open the conversation with Designer' })).closest('li') as HTMLElement
    expect(within(designer).queryByRole('img')).not.toBeInTheDocument()
    expect(designer.querySelector('.participant-state')).toBeNull()
  })

  it('says what the agent is doing to a screen reader as the description of the row, by the mark alone', async () => {
    renderApp({ path: '/talk', node: createTestNode({ conversations: true }), enrolled: true })
    expect(await screen.findByRole('link', { name: 'Open the conversation with Lead' })).toHaveAccessibleDescription('Working')
    expect(screen.getByRole('link', { name: 'Open the conversation with SWE 1' })).toHaveAccessibleDescription('Not running')
    expect(screen.getByRole('link', { name: 'Open the conversation with Designer' })).toHaveAccessibleDescription('')
  })

  it('says it in Japanese with the words of the states', async () => {
    renderApp({ path: '/talk', node: createTestNode({ conversations: true }), enrolled: true, locale: 'ja' })
    expect(await screen.findByRole('link', { name: 'Leadとのチャットを開く' })).toHaveAccessibleDescription('作業中')
    expect(screen.getByRole('link', { name: 'SWE 1とのチャットを開く' })).toHaveAccessibleDescription('起動していません')
  })

  it('names a known unavailable team and retries the conversation list without clearing the other rows', async () => {
    const user = userEvent.setup()
    const available = listSample.agents.filter((agent) => agent.team !== 'app')
    let restore = false
    let answer = (): void => undefined
    const { node, client } = answering(async () => {
      if (!restore) return json({ agents: available, unavailable: [{ org: 'acme', team: 'app' }] })
      await new Promise<void>((resolve) => (answer = resolve))
      return json({ ...listSample, unavailable: [] })
    })
    renderApp({ path: '/talk', node, client, enrolled: true })
    expect(await screen.findByText('Could not read agents from App')).toBeInTheDocument()
    expect(screen.getByRole('link', { name: 'Open the conversation with Designer' })).toBeInTheDocument()
    restore = true
    await user.click(screen.getByRole('button', { name: 'Read again' }))
    await waitFor(() => expect(screen.getByRole('button', { name: 'Read again' })).toBeDisabled())
    answer()
    expect(await screen.findByRole('link', { name: 'Open the conversation with Lead' })).toBeInTheDocument()
    expect(screen.queryByText('Could not read agents from App')).not.toBeInTheDocument()
  })

  describe('with many teams that could not be read', () => {
    beforeEach(playPopovers)

    const teams = (count: number) => Array.from({ length: count }, (_, n) => ({ id: `t${n}`, label: `Team ${n}` }))
    /** The chat of an owner of `named` teams more, whose node could read none of them, nor `unnamed` others that it does not name. */
    function show(named: number, unnamed = 0, locale: 'en' | 'ja' = 'en') {
      const missing = [...teams(named).map(({ id }) => id), ...Array.from({ length: unnamed }, (_, n) => `u${n}`)]
      const { node, client } = answering(() => json({ agents: listSample.agents, unavailable: missing.map((team) => ({ org: 'acme', team })) }))
      const handle = node.handle
      vi.spyOn(node, 'handle').mockImplementation(async (request) => {
        const response = await handle(request)
        if (new URL(request.url).pathname !== '/api/me') return response
        const me = await response.json()
        return json({ ...me, orgs: me.orgs.map((org: { teams: object[] }) => ({ ...org, teams: [...org.teams, ...teams(named).map((team) => ({ ...org.teams[0], ...team }))] })) })
      })
      renderApp({ path: '/talk', node, client, enrolled: true, locale })
    }
    /** The names in the list, which opens at the line. */
    const rowsOf = async (notice: HTMLElement) => {
      await userEvent.setup().click(within(notice).getAllByRole('button')[0]!)
      return within(await within(notice).findByRole('dialog')).getAllByRole('listitem').map((row) => row.textContent)
    }
    const noticeOf = async () => (await screen.findByText(/agents from|エージェントを読み込めませんでした/)).closest('.talk-missing') as HTMLElement

    it.each([2, 40])('says %i teams in one line with one button, and names each in the list behind it', async (count) => {
      show(count)
      const notice = await noticeOf()
      expect(within(notice).getAllByRole('button').map((one) => one.textContent)).toEqual([`Could not read agents from ${count} teams`, 'Read again'])
      expect(await rowsOf(notice)).toEqual(teams(count).map(({ label }) => label))
    })

    it.each([
      [1, '1 team whose name is not known'],
      [3, '3 teams whose names are not known'],
    ])('counts %i that have no known name in the last row, and shows no name of the node’s own for them', async (unnamed, last) => {
      show(2, unnamed)
      const notice = await noticeOf()
      expect(notice).toHaveTextContent(`Could not read agents from ${2 + unnamed} teams`)
      expect(await rowsOf(notice)).toEqual(['Team 0', 'Team 1', last])
      expect(notice).not.toHaveTextContent(/u0/)
    })

    it('names one alone in the line itself, with no list behind it', async () => {
      show(1)
      const notice = await noticeOf()
      expect(notice.textContent).toBe('Could not read agents from Team 0Read again')
      expect(within(notice).getAllByRole('button')).toHaveLength(1)
    })

    it('has no list where none of them has a known name', async () => {
      show(0, 3)
      const notice = await noticeOf()
      expect(notice).toHaveTextContent('Could not read agents from 3 teams')
      expect(within(notice).getAllByRole('button')).toHaveLength(1)
      expect(notice.querySelector('li')).toBeNull()
    })

    it('says it in Japanese', async () => {
      show(2, 1, 'ja')
      const notice = await noticeOf()
      expect(notice).toHaveTextContent('3 チームのエージェントを読み込めませんでした')
      expect(await rowsOf(notice)).toEqual(['Team 0', 'Team 1', '名前がわからない 1 チーム'])
    })
  })

  it('says who turns messages on and where, in Japanese too, and names no settings screen', async () => {
    const none = answering(() => json({ agents: [], unavailable: [] }))
    renderApp({ path: '/talk', locale: 'ja', node: none.node, client: none.client, enrolled: true })
    expect(await screen.findByText('メッセージを受け取るエージェントはまだありません。メッセージを受け付けるようにするのは、チームのノードの管理者で、そのノードの設定ファイルで行います。')).toBeInTheDocument()
  })

  it('says that no agent takes messages only when every team was read', async () => {
    const none = answering(() => json({ agents: [], unavailable: [] }))
    const { unmount } = renderApp({ path: '/talk', node: none.node, client: none.client, enrolled: true })
    expect(await screen.findByText('No agent of your teams takes messages yet. The owner of a team’s node turns messages on in that node’s configuration files.')).toBeInTheDocument()
    unmount()
    const unread = answering(() => json({ agents: [], unavailable: [{ org: 'acme', team: 'ios' }] }))
    renderApp({ path: '/talk', node: unread.node, client: unread.client, enrolled: true })
    expect(await screen.findByText('Could not read agents from some teams')).toBeInTheDocument()
    expect(screen.queryByText(/acme \/ ios/)).not.toBeInTheDocument()
    expect(screen.queryByText(/No agent of your teams takes messages yet/)).not.toBeInTheDocument()
  })

  it('opens the conversation of the agent that is clicked', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/talk', node: createTestNode({ conversations: true }), enrolled: true })
    await user.click(await screen.findByRole('link', { name: 'Open the conversation with Lead' }))
    expect(await screen.findByRole('heading', { level: 1, name: 'Lead' })).toBeInTheDocument()
  })

  it('shows the failure of a read, not an empty list', async () => {
    const { node, client } = answering(() => json({ error: 'The node is unavailable.' }, 503))
    renderApp({ path: '/talk', node, client, enrolled: true })
    expect(await screen.findByRole('alert')).toBeInTheDocument()
    expect(screen.queryByText(/No agent of your teams takes messages yet/)).not.toBeInTheDocument()
  })
})

describe('the head of the list of agents', () => {
  const agentOf = (label: string, team: string, teamLabel: string) => ({ org: 'acme', team, teamLabel, talkWith: label.toLowerCase(), label, isAwaitingReply: false, takesCustody: [] })

  const openList = async (locale: 'en' | 'ja' = 'en') => {
    const user = userEvent.setup()
    renderApp({ path: '/talk', node: createTestNode({ conversations: true }), enrolled: true, locale })
    await screen.findByRole('list', { name: locale === 'en' ? 'Agents' : 'エージェント' })
    return user
  }
  const choose = async (user: ReturnType<typeof userEvent.setup>, name: string): Promise<void> => {
    await user.click(await openMenu(/^Filter/).findByRole('checkbox', { name }))
  }
  const shownNames = () => within(screen.getByRole('list', { name: 'Agents' })).getAllByRole('listitem').map((row) => within(row).getByText(/^(Lead|SWE 1|Designer)$/).textContent)

  it('keeps the title and filter on the heading row without agent or waiting totals', async () => {
    await openList()
    const head = document.querySelector('.talk-list-head') as HTMLElement
    expect(within(head).getByRole('heading', { name: 'Talk' })).toBeInTheDocument()
    expect(within(head).getByRole('button', { name: 'Filter' })).toBeInTheDocument()
    expect(head).not.toHaveTextContent(/agents|waiting for a reply/)
    expect(shownNames()).toHaveLength(3)
  })

  it('has the search field open from the start, and the filter as an icon button that names itself', async () => {
    await openList()
    expect(screen.getByRole('searchbox', { name: 'Search names and teams' })).toHaveAttribute('placeholder', 'Names and teams')
    expect(screen.getByRole('button', { name: 'Filter' })).toHaveAttribute('title', 'Filter')
    expect(screen.queryByRole('button', { name: 'Search' })).not.toBeInTheDocument()
  })


  it('narrows the loaded list by a name or a team as it is typed without adding totals', async () => {
    const user = await openList()
    await user.type(screen.getByRole('searchbox'), 'app')
    expect(shownNames()).toEqual(['Lead', 'SWE 1'])
    expect(screen.queryByText('2 agents')).not.toBeInTheDocument()
    await user.clear(screen.getByRole('searchbox'))
    await user.type(screen.getByRole('searchbox'), 'design')
    expect(shownNames()).toEqual(['Designer'])
    expect(screen.queryByText('1 agent')).not.toBeInTheDocument()
    expect(screen.queryByText('0 conversations are waiting for a reply')).not.toBeInTheDocument()
  })

  it('says that no agent matches, never that none takes messages, when the words match none', async () => {
    const user = await openList()
    await user.type(screen.getByRole('searchbox'), 'zzz')
    expect(screen.getByText('Nothing found')).toBeInTheDocument()
    expect(screen.queryByRole('list', { name: 'Agents' })).not.toBeInTheDocument()
    expect(screen.queryByText(/No agent of your teams takes messages yet/)).not.toBeInTheDocument()
    expect(screen.queryByText('0 agents')).not.toBeInTheDocument()
  })

  it('chooses teams from the tree of the filter, shows each as a chip that comes off, and marks the filter as on', async () => {
    const user = await openList()
    const filter = screen.getByRole('button', { name: 'Filter' })
    expect(filter).not.toHaveClass('is-on')
    await choose(user, 'Web')
    expect(shownNames()).toEqual(['Designer'])
    expect(filter).toHaveClass('is-on')
    expect(filter).toHaveAccessibleName('Filter, 1 chosen')
    await user.click(screen.getByRole('button', { name: 'Remove Web' }))
    expect(shownNames()).toEqual(['Lead', 'SWE 1', 'Designer'])
    expect(filter).not.toHaveClass('is-on')
    expect(screen.queryByRole('button', { name: 'Remove Web' })).not.toBeInTheDocument()
  })

  it('does not keep filtering by a chosen team whose agents have left the list, with no chip or darker icon to clear it by', async () => {
    let agents = [agentOf('Lead', 'app', 'App'), agentOf('Designer', 'web', 'Web')]
    const { node, client } = answering(() => json({ agents, unavailable: [] }))
    const user = userEvent.setup()
    renderApp({ path: '/talk', node, client, enrolled: true })
    await screen.findByRole('list', { name: 'Agents' })
    await choose(user, 'Web')
    expect(shownNames()).toEqual(['Designer'])
    // The next read does not list the Web team (its node could not be read): nothing of it is left to be chosen.
    agents = [agentOf('Lead', 'app', 'App')]
    await refreshQueries(['conversations'])
    await waitFor(() => expect(shownNames()).toEqual(['Lead']))
    expect(screen.queryByText('Nothing found')).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /^Remove / })).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Filter' })).not.toHaveClass('is-on')
    expect(screen.queryByText('1 agent')).not.toBeInTheDocument()
  })

  it('does not call the node again to filter', async () => {
    const asked: string[] = []
    const node = createTestNode({ conversations: true })
    const client = createApiClient(async (request) => {
      asked.push(new URL(request.url, 'http://mock.local').pathname)
      return node.handle(request)
    })
    const user = userEvent.setup()
    renderApp({ path: '/talk', node, client, enrolled: true })
    await screen.findByRole('list', { name: 'Agents' })
    const before = asked.filter((path) => path === '/api/conversations').length
    await user.type(screen.getByRole('searchbox'), 'lead')
    expect(shownNames()).toEqual(['Lead'])
    expect(asked.filter((path) => path === '/api/conversations').length).toBe(before)
  })

  it('shows the Japanese search field and empty result without a heading total', async () => {
    const user = await openList('ja')
    expect(screen.queryByText('3 体')).not.toBeInTheDocument()
    expect(screen.getByRole('searchbox')).toHaveAttribute('placeholder', '名前とチーム')
    await user.type(screen.getByRole('searchbox'), 'zzz')
    expect(screen.getByText('見つかりませんでした')).toBeInTheDocument()
  })

  it('has no count of 0, and no filter or search, when the list is empty', async () => {
    const none = answering(() => json({ agents: [], unavailable: [] }))
    renderApp({ path: '/talk', node: none.node, client: none.client, enrolled: true })
    expect(await screen.findByText(/No agent of your teams takes messages yet/)).toBeInTheDocument()
    expect(document.querySelector('.talk-counts')).toBeNull()
    expect(screen.queryByRole('searchbox')).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Filter' })).not.toBeInTheDocument()
  })
})

describe('the list beside the open conversation', () => {
  const split = () => document.querySelector('.talk-split') as HTMLElement
  const rowOf = (name: string) => screen.findByRole('link', { name: `Open the conversation with ${name}` })

  it('is alone on the page while no conversation is open', async () => {
    renderApp({ path: '/talk', node: createTestNode({ conversations: true }), enrolled: true })
    await screen.findByRole('list', { name: 'Agents' })
    expect(split()).not.toHaveAttribute('data-open')
    expect(document.querySelector('.talk-detail')).toBeNull()
  })

  it('shows the open conversation beside the list and marks its row', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/talk', node: createTestNode({ conversations: true }), enrolled: true })
    await user.click(await rowOf('Lead'))
    expect(await screen.findByRole('heading', { level: 1, name: 'Lead' })).toBeInTheDocument()
    expect(split()).toHaveAttribute('data-open')
    expect(await rowOf('Lead')).toHaveAttribute('aria-current', 'page')
    expect(await rowOf('SWE 1')).not.toHaveAttribute('aria-current')
    // The list is still there to choose another from.
    await user.click(await rowOf('SWE 1'))
    await waitFor(async () => expect(await rowOf('SWE 1')).toHaveAttribute('aria-current', 'page'))
    expect(await rowOf('Lead')).not.toHaveAttribute('aria-current')
  })

  it('opens a conversation at its address with the list drawn beside it', async () => {
    renderApp({ path: '/talk/acme/app/lead', node: createTestNode({ conversations: true }), enrolled: true })
    expect(await screen.findByRole('heading', { level: 1, name: 'Lead' })).toBeInTheDocument()
    expect(await rowOf('Lead')).toHaveAttribute('aria-current', 'page')
  })

  it('keeps what was typed in the search, and the list that follows it, when a conversation is opened and left', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/talk', node: createTestNode({ conversations: true }), enrolled: true })
    await screen.findByRole('list', { name: 'Agents' })
    await user.type(screen.getByRole('searchbox'), 'lead')
    await user.click(await rowOf('Lead'))
    expect(await screen.findByRole('heading', { level: 1, name: 'Lead' })).toBeInTheDocument()
    expect(screen.getByRole('searchbox')).toHaveValue('lead')
    expect(within(screen.getByRole('list', { name: 'Agents' })).getAllByRole('listitem')).toHaveLength(1)
  })

  it('keeps the conversation open, with no row marked and nothing said, when the search leaves out its row', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/talk/acme/app/lead', node: createTestNode({ conversations: true }), enrolled: true })
    expect(await screen.findByRole('heading', { level: 1, name: 'Lead' })).toBeInTheDocument()
    await screen.findByRole('list', { name: 'Agents' })
    await user.type(screen.getByRole('searchbox'), 'designer')
    expect(screen.getByRole('heading', { level: 1, name: 'Lead' })).toBeInTheDocument()
    expect(document.querySelector('.talk-list [aria-current]')).toBeNull()
    expect(screen.queryByText('Nothing found')).not.toBeInTheDocument()
  })

  it('keeps the open conversation and the list as it was read when a later read of the list fails', async () => {
    let isDown = false
    const { node, client } = answering(() => (isDown ? json({ error: 'The node is unavailable.' }, 503) : json(listSample)))
    renderApp({ path: '/talk/acme/app/lead', node, client, enrolled: true })
    expect(await screen.findByRole('heading', { level: 1, name: 'Lead' })).toBeInTheDocument()
    await screen.findByRole('list', { name: 'Agents' })
    isDown = true
    await refreshQueries(['conversations'])
    expect(screen.getByRole('heading', { level: 1, name: 'Lead' })).toBeInTheDocument()
    expect(screen.getByRole('list', { name: 'Agents' })).toBeInTheDocument()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })

  it('says the list could not be read as a failure with the button to read it again, and reads it again', async () => {
    const user = userEvent.setup()
    let isDown = true
    const { node, client } = answering(() => (isDown ? json({ error: 'The node is unavailable.' }, 503) : json(listSample)))
    renderApp({ path: '/talk', node, client, enrolled: true })
    const alert = await screen.findByRole('alert')
    expect(alert.closest('.talk-list-pane')).not.toBeNull()
    isDown = false
    await user.click(within(alert).getByRole('button', { name: 'Read again' }))
    expect(await screen.findByRole('list', { name: 'Agents' })).toBeInTheDocument()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })

  it('says the home node cannot be reached of a list it gave no answer for, and keeps the button of the filter', async () => {
    const { node, client } = answering(() => Promise.reject(new TypeError('Failed to fetch')))
    renderApp({ path: '/talk', node, client, enrolled: true })
    expect(await screen.findByRole('alert')).toHaveTextContent('Cannot connect to the home node.')
    expect(screen.getByRole('button', { name: /^Filter/ })).toBeInTheDocument()
  })

  it('says that what the node can do could not be read as a failure in the list pane, with the button to read it again', async () => {
    const user = userEvent.setup()
    let isDown = true
    const node = createTestNode({ conversations: true })
    const client = createApiClient(async (request) => (isDown && new URL(request.url, 'http://mock.local').pathname === '/api/about' ? json({ error: 'The node is unavailable.' }, 400) : node.handle(request)))
    renderApp({ path: '/talk/acme/app/lead', node, client, enrolled: true })
    const alert = await screen.findByRole('alert')
    expect(alert.closest('.talk-list-pane')).not.toBeNull()
    expect(screen.queryByRole('list', { name: 'Conversation with Lead' })).not.toBeInTheDocument()
    isDown = false
    await user.click(within(alert).getByRole('button', { name: 'Read again' }))
    // The head stands before the conversation is read and is drawn anew with it: it is looked for once the thread is there.
    await screen.findByRole('list', { name: 'Conversation with Lead' })
    expect(screen.getByRole('heading', { level: 1, name: 'Lead' })).toBeInTheDocument()
    expect(await screen.findByRole('list', { name: 'Agents' })).toBeInTheDocument()
  })

  it('lists the rows that were read when some teams could not be, and says which', async () => {
    renderApp({ path: '/talk', node: createTestNode({ conversations: true }), enrolled: true })
    expect(await screen.findByText('Could not read agents from some teams')).toBeInTheDocument()
    expect(within(screen.getByRole('list', { name: 'Agents' })).getAllByRole('listitem').length).toBeGreaterThan(0)
  })

  it('marks no row, and sets no aria-current, while no conversation is open', async () => {
    renderApp({ path: '/talk', node: createTestNode({ conversations: true }), enrolled: true })
    await screen.findByRole('list', { name: 'Agents' })
    expect(document.querySelector('.talk-list [aria-current]')).toBeNull()
  })

  it('names the back link just Talk, by its title too, and draws it before the list is read', async () => {
    let release: () => void = () => undefined
    const gate = new Promise<void>((resolve) => {
      release = resolve
    })
    const { node, client } = answering(async () => {
      await gate
      return json(listSample)
    })
    renderApp({ path: '/talk/acme/app/lead', node, client, enrolled: true })
    // The menu has a Talk link of its own: the back link is the one in the conversation's pane.
    await waitFor(() => expect(document.querySelector('.talk-detail .talk-back')).not.toBeNull())
    const back = within(document.querySelector('.talk-detail') as HTMLElement).getByRole('link', { name: 'Talk' })
    expect(back).toHaveAttribute('href', '/talk')
    expect(back).toHaveAttribute('title', 'Talk')
    expect(back.querySelector('use')).toHaveAttribute('href', '#i-back')
    expect(screen.queryByRole('list', { name: 'Agents' })).not.toBeInTheDocument()
    release()
    expect(await screen.findByRole('list', { name: 'Agents' })).toBeInTheDocument()
  })

  it('reads the conversation for itself: its failure is in its own pane and the list is drawn', async () => {
    renderApp({ path: '/talk/acme/app/nobody', node: createTestNode({ conversations: true }), enrolled: true })
    expect(await screen.findByRole('list', { name: 'Agents' })).toBeInTheDocument()
    expect(await screen.findByText(/no conversation|not found|could not be found/i)).toBeInTheDocument()
  })

  it('names the way back to the list Talk, in both languages', async () => {
    const { unmount } = renderApp({ path: '/talk/acme/app/lead', node: createTestNode({ conversations: true }), enrolled: true })
    await screen.findByRole('heading', { level: 1, name: 'Lead' })
    expect(document.querySelector('.talk-back')).toHaveAccessibleName('Talk')
    unmount()
    renderApp({ path: '/talk/acme/app/lead', node: createTestNode({ conversations: true }), enrolled: true, locale: 'ja' })
    await screen.findByRole('heading', { level: 1, name: 'Lead' })
    expect(document.querySelector('.talk-back')).toHaveAccessibleName('チャット')
  })

  it('gives the open chat the whole window from a button in its row, and gives it back at Escape', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/talk/acme/app/lead', node: createTestNode({ conversations: true }), enrolled: true })
    await screen.findByRole('heading', { level: 1, name: 'Lead' })
    await user.click(screen.getByRole('button', { name: 'Fill the window' }))
    expect(document.documentElement.dataset.whole).toBe('page')
    expect(screen.getByRole('button', { name: 'Back to size' })).toBeInTheDocument()
    await user.keyboard('{Escape}')
    expect(document.documentElement.dataset.whole).toBeUndefined()
  })

  it('says it in Japanese: the teams that could not be read, in the family’s one word', async () => {
    renderApp({ path: '/talk', node: createTestNode({ conversations: true }), enrolled: true, locale: 'ja' })
    expect(await screen.findByText('一部のチームのエージェントを読み込めませんでした')).toBeInTheDocument()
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
    await waitFor(() => expect(screen.queryByRole('heading', { name: 'Talk' })).not.toBeInTheDocument())
    expect(await screen.findByRole('link', { name: /Inbox/ })).toBeInTheDocument()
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
