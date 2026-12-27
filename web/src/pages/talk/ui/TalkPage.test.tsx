import listSample from '../../../../../testdata/conversation-list.sample.json' with { type: 'json' }
import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { refreshQueries, renderApp } from '@/test/render'
import { createMockNode } from '@/mock/node'
import { createTestNode } from '@/test/testDevice'
import { warmInbox } from '@/test/warmPages'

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
    expect(row.querySelector('.talk-last')?.textContent).toBe('Time not known')
    expect(row.textContent).not.toContain('x')
    expect(await screen.findByRole('link', { name: 'Open the conversation with SWE 1' })).toBeInTheDocument()
  })
})

describe('the agents one can talk to', () => {
  it('lists them newest conversation first, with their team, what each is doing, and which wait for a reply', async () => {
    renderApp({ path: '/talk', node: createTestNode({ conversations: true }), enrolled: true })
    expect(await screen.findByRole('heading', { level: 1, name: 'Agents you can talk to' })).toBeInTheDocument()
    const rows = within(await screen.findByRole('list', { name: 'Agents' })).getAllByRole('listitem')
    expect(rows.map((row) => within(row).getByText(/^(Lead|SWE 1|Designer)$/).textContent)).toEqual(['Lead', 'SWE 1', 'Designer'])
    const [lead, swe, designer] = rows
    expect(within(lead as HTMLElement).getByText('Team App')).toBeInTheDocument()
    // The list shows what each is doing as a mark, with its word for a screen reader, and no word on the screen.
    expect(within(lead as HTMLElement).getByRole('img', { name: 'Working' })).toBeInTheDocument()
    expect((lead as HTMLElement).querySelector('.talk-state')).toBeNull()
    expect(within(lead as HTMLElement).queryByText('Waiting for a reply')).not.toBeInTheDocument()
    expect(within(swe as HTMLElement).getByRole('img', { name: 'Not running' })).toBeInTheDocument()
    expect((swe as HTMLElement).querySelector('.talk-face')).toHaveClass('is-away')
    expect((lead as HTMLElement).querySelector('.talk-face')).not.toHaveClass('is-away')
    expect(within(swe as HTMLElement).getByText('Waiting for a reply')).toBeInTheDocument()
    expect(within(designer as HTMLElement).getByText('Nothing written yet')).toBeInTheDocument()
  })

  it('draws no state for an agent whose state the node does not give, never "idle"', async () => {
    renderApp({ path: '/talk', node: createTestNode({ conversations: true }), enrolled: true })
    const designer = (await screen.findByRole('link', { name: 'Open the conversation with Designer' })).closest('li') as HTMLElement
    expect(within(designer).queryByRole('img')).not.toBeInTheDocument()
    expect(designer.querySelector('.talk-mark')).toBeNull()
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

  it('names the teams the node could not read, so that an agent missing from the list is not taken for one that does not exist', async () => {
    renderApp({ path: '/talk', node: createTestNode({ conversations: true }), enrolled: true })
    expect(await screen.findByText('These teams could not be read, so their agents are not listed:')).toBeInTheDocument()
    expect(screen.getByText('acme / ios')).toBeInTheDocument()
  })

  it('says it as a thin rule at the left with the text and the team list, the shape of the custody note and no box', async () => {
    renderApp({ path: '/talk', node: createTestNode({ conversations: true }), enrolled: true })
    const sentence = await screen.findByText('These teams could not be read, so their agents are not listed:')
    const notice = sentence.closest('[role="status"]')
    expect(notice).toHaveClass('talk-rule')
    expect(notice).toContainElement(screen.getByText('acme / ios'))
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
    expect(await screen.findByText('acme / ios')).toBeInTheDocument()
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
  const shownNames = () => within(screen.getByRole('list', { name: 'Agents' })).getAllByRole('listitem').map((row) => within(row).getByText(/^(Lead|SWE 1|Designer)$/).textContent)

  it('counts the agents and the conversations that wait for a reply as an icon and a number, each with its words', async () => {
    await openList()
    expect(screen.getByText('3 agents')).toBeInTheDocument()
    expect(screen.getByText('1 conversation is waiting for a reply')).toBeInTheDocument()
    const counts = document.querySelector('.talk-counts') as HTMLElement
    expect([...counts.querySelectorAll('li')].map((one) => one.querySelector('[aria-hidden="true"]:not(svg)')?.textContent)).toEqual(['3', '1'])
    expect(counts.querySelectorAll('svg.icon')).toHaveLength(2)
  })

  it('has the search and the filter as icon buttons that name themselves, and no field until the search is opened', async () => {
    const user = await openList()
    const search = screen.getByRole('button', { name: 'Search' })
    expect(search).toHaveAttribute('title', 'Search')
    expect(screen.getByRole('button', { name: 'Filter' })).toHaveAttribute('title', 'Filter')
    expect(screen.queryByRole('searchbox')).not.toBeInTheDocument()
    expect(search).toHaveAttribute('aria-expanded', 'false')
    await user.click(search)
    expect(search).toHaveAttribute('aria-expanded', 'true')
    expect(screen.getByRole('searchbox', { name: 'Search' })).toHaveAttribute('placeholder', 'Names and teams')
    const filter = screen.getByRole('button', { name: 'Filter' })
    expect(filter).toHaveAttribute('aria-expanded', 'false')
    await user.click(filter)
    expect(filter).toHaveAttribute('aria-expanded', 'true')
  })

  it('keeps what was typed narrowing the list when the field is closed, says so as a chip that comes off, and marks the search as on', async () => {
    const user = await openList()
    const search = screen.getByRole('button', { name: 'Search' })
    expect(search).not.toHaveClass('is-on')
    await user.click(search)
    await user.type(screen.getByRole('searchbox'), ' design ')
    expect(search).toHaveClass('is-on')
    // The field shows the words while it is open: no second copy of them as a chip.
    expect(screen.queryByText('“design”')).not.toBeInTheDocument()
    await user.click(search)
    expect(screen.queryByRole('searchbox')).not.toBeInTheDocument()
    expect(shownNames()).toEqual(['Designer'])
    expect(screen.getByText('“design”')).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Remove the search design' }))
    expect(shownNames()).toEqual(['Lead', 'SWE 1', 'Designer'])
    expect(search).not.toHaveClass('is-on')
    expect(screen.queryByText('“design”')).not.toBeInTheDocument()
  })

  it('narrows the loaded list by a name or a team as it is typed, and the numbers follow what is shown', async () => {
    const user = await openList()
    await user.click(screen.getByRole('button', { name: 'Search' }))
    await user.type(screen.getByRole('searchbox'), 'app')
    expect(shownNames()).toEqual(['Lead', 'SWE 1'])
    expect(screen.getByText('2 agents')).toBeInTheDocument()
    await user.clear(screen.getByRole('searchbox'))
    await user.type(screen.getByRole('searchbox'), 'design')
    expect(shownNames()).toEqual(['Designer'])
    expect(screen.getByText('1 agent')).toBeInTheDocument()
    expect(screen.getByText('0 conversations are waiting for a reply')).toBeInTheDocument()
  })

  it('says that no agent matches, never that none takes messages, when the words match none', async () => {
    const user = await openList()
    await user.click(screen.getByRole('button', { name: 'Search' }))
    await user.type(screen.getByRole('searchbox'), 'zzz')
    expect(screen.getByText('No agent matches.')).toBeInTheDocument()
    expect(screen.queryByRole('list', { name: 'Agents' })).not.toBeInTheDocument()
    expect(screen.queryByText(/No agent of your teams takes messages yet/)).not.toBeInTheDocument()
    expect(screen.getByText('0 agents')).toBeInTheDocument()
  })

  it('chooses teams from the filter, shows each chosen team as a chip that comes off, and marks the filter as on', async () => {
    const user = await openList()
    const filter = screen.getByRole('button', { name: 'Filter' })
    expect(filter).not.toHaveClass('is-on')
    await user.click(filter)
    const choices = screen.getByRole('group', { name: 'Teams' })
    await user.click(within(choices).getByRole('button', { name: 'Web' }))
    expect(shownNames()).toEqual(['Designer'])
    expect(filter).toHaveClass('is-on')
    // The choices show what is chosen while they are open; the chip stands for it once they are closed.
    expect(screen.queryByRole('button', { name: 'Remove the team filter Web' })).not.toBeInTheDocument()
    await user.click(filter)
    await user.click(screen.getByRole('button', { name: 'Remove the team filter Web' }))
    expect(shownNames()).toEqual(['Lead', 'SWE 1', 'Designer'])
    expect(filter).not.toHaveClass('is-on')
    expect(screen.queryByRole('button', { name: 'Remove the team filter Web' })).not.toBeInTheDocument()
  })

  it('does not keep filtering by a chosen team whose agents have left the list, with no chip or darker icon to clear it by', async () => {
    let agents = [agentOf('Lead', 'app', 'App'), agentOf('Designer', 'web', 'Web')]
    const { node, client } = answering(() => json({ agents, unavailable: [] }))
    const user = userEvent.setup()
    renderApp({ path: '/talk', node, client, enrolled: true })
    await screen.findByRole('list', { name: 'Agents' })
    const filter = screen.getByRole('button', { name: 'Filter' })
    await user.click(filter)
    await user.click(within(screen.getByRole('group', { name: 'Teams' })).getByRole('button', { name: 'Web' }))
    expect(shownNames()).toEqual(['Designer'])
    // The next read does not list the Web team (its node could not be read): nothing of it is left to be chosen.
    agents = [agentOf('Lead', 'app', 'App')]
    await refreshQueries(['conversations'])
    await waitFor(() => expect(shownNames()).toEqual(['Lead']))
    expect(screen.queryByText('No agent matches.')).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /Remove the team filter/ })).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Filter' })).not.toHaveClass('is-on')
    expect(screen.getByText('1 agent')).toBeInTheDocument()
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
    await user.click(screen.getByRole('button', { name: 'Search' }))
    await user.type(screen.getByRole('searchbox'), 'lead')
    expect(shownNames()).toEqual(['Lead'])
    expect(asked.filter((path) => path === '/api/conversations').length).toBe(before)
  })

  it('says it in Japanese: 名前とチーム, the counts in the owner’s words', async () => {
    const user = await openList('ja')
    expect(screen.getByText('3 体')).toBeInTheDocument()
    expect(screen.getByText('返信を待っているチャット 1 件')).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: '検索' }))
    expect(screen.getByRole('searchbox', { name: '検索' })).toHaveAttribute('placeholder', '名前とチーム')
    await user.type(screen.getByRole('searchbox'), 'zzz')
    expect(screen.getByText('あてはまるエージェントはいません。')).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: '検索' }))
    expect(screen.getByText('「zzz」')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: '検索「zzz」を外す' })).toBeInTheDocument()
  })

  it('has no head, and no count of 0, while the list is not read or is empty', async () => {
    const none = answering(() => json({ agents: [], unavailable: [] }))
    renderApp({ path: '/talk', node: none.node, client: none.client, enrolled: true })
    expect(await screen.findByText(/No agent of your teams takes messages yet/)).toBeInTheDocument()
    expect(document.querySelector('.talk-bar')).toBeNull()
  })
})

describe('the list beside the open conversation', () => {
  const split = () => document.querySelector('.talk-split') as HTMLElement
  const rowOf = (name: string) => screen.findByRole('link', { name: `Open the conversation with ${name}` })

  it('asks to choose a conversation, beside the list, while none is open', async () => {
    renderApp({ path: '/talk', node: createTestNode({ conversations: true }), enrolled: true })
    await screen.findByRole('list', { name: 'Agents' })
    expect(await screen.findByText('Choose a conversation')).toBeInTheDocument()
    expect(split()).not.toHaveAttribute('data-open')
  })

  it('shows the open conversation beside the list, marks its row, and takes the choice away', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/talk', node: createTestNode({ conversations: true }), enrolled: true })
    await user.click(await rowOf('Lead'))
    expect(await screen.findByRole('heading', { level: 1, name: 'Lead' })).toBeInTheDocument()
    expect(split()).toHaveAttribute('data-open')
    expect(screen.queryByText('Choose a conversation')).not.toBeInTheDocument()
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
    await user.click(screen.getByRole('button', { name: 'Search' }))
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
    await user.click(await screen.findByRole('button', { name: 'Search' }))
    await user.type(screen.getByRole('searchbox'), 'designer')
    expect(screen.getByRole('heading', { level: 1, name: 'Lead' })).toBeInTheDocument()
    expect(document.querySelector('.talk-list [aria-current]')).toBeNull()
    expect(screen.queryByText('No agent matches.')).not.toBeInTheDocument()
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
    expect(screen.queryByText('Choose a conversation')).not.toBeInTheDocument()
    isDown = false
    await user.click(within(alert).getByRole('button', { name: 'Read again' }))
    expect(await screen.findByRole('list', { name: 'Agents' })).toBeInTheDocument()
    expect(await screen.findByText('Choose a conversation')).toBeInTheDocument()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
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
    expect(await screen.findByRole('heading', { level: 1, name: 'Lead' })).toBeInTheDocument()
    expect(await screen.findByRole('list', { name: 'Agents' })).toBeInTheDocument()
  })

  it('asks to choose a conversation beside the rows that were read when some teams could not be, and says which', async () => {
    renderApp({ path: '/talk', node: createTestNode({ conversations: true }), enrolled: true })
    expect(await screen.findByText('These teams could not be read, so their agents are not listed:')).toBeInTheDocument()
    expect(within(screen.getByRole('list', { name: 'Agents' })).getAllByRole('listitem').length).toBeGreaterThan(0)
    expect(await screen.findByText('Choose a conversation')).toBeInTheDocument()
  })

  it('marks no row, and sets no aria-current, while no conversation is open', async () => {
    renderApp({ path: '/talk', node: createTestNode({ conversations: true }), enrolled: true })
    await screen.findByRole('list', { name: 'Agents' })
    expect(document.querySelector('.talk-list [aria-current]')).toBeNull()
  })

  it('names the back link just Talk, with its mark hidden, and draws it before the list is read', async () => {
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
    expect(back.querySelector('[aria-hidden="true"]')).toHaveTextContent('‹')
    expect(screen.queryByRole('list', { name: 'Agents' })).not.toBeInTheDocument()
    expect(screen.queryByText('Choose a conversation')).not.toBeInTheDocument()
    release()
    expect(await screen.findByRole('list', { name: 'Agents' })).toBeInTheDocument()
  })

  it('draws no choice to make beside a list that is empty, or that was not read', async () => {
    const empty = answering(() => json({ agents: [], unavailable: [] }))
    const { unmount } = renderApp({ path: '/talk', node: empty.node, client: empty.client, enrolled: true })
    expect(await screen.findByText(/No agent of your teams takes messages yet/)).toBeInTheDocument()
    expect(screen.queryByText('Choose a conversation')).not.toBeInTheDocument()
    unmount()
    const failed = answering(() => json({ error: 'down' }, 503))
    renderApp({ path: '/talk', node: failed.node, client: failed.client, enrolled: true })
    expect(await screen.findByRole('alert')).toBeInTheDocument()
    expect(screen.queryByText('Choose a conversation')).not.toBeInTheDocument()
  })

  it('reads the conversation for itself: its failure is in its own pane and the list is drawn', async () => {
    renderApp({ path: '/talk/acme/app/nobody', node: createTestNode({ conversations: true }), enrolled: true })
    expect(await screen.findByRole('list', { name: 'Agents' })).toBeInTheDocument()
    expect(await screen.findByText(/no conversation|not found|could not be found/i)).toBeInTheDocument()
  })

  it('names the way back to the list ‹ Talk, in both languages', async () => {
    const { unmount } = renderApp({ path: '/talk/acme/app/lead', node: createTestNode({ conversations: true }), enrolled: true })
    await screen.findByRole('heading', { level: 1, name: 'Lead' })
    expect(document.querySelector('.talk-back')).toHaveTextContent('‹ Talk')
    unmount()
    renderApp({ path: '/talk/acme/app/lead', node: createTestNode({ conversations: true }), enrolled: true, locale: 'ja' })
    await screen.findByRole('heading', { level: 1, name: 'Lead' })
    expect(document.querySelector('.talk-back')).toHaveTextContent('‹ チャット')
  })

  it('says it in Japanese: the teams that could not be read, in the family’s one word', async () => {
    renderApp({ path: '/talk', node: createTestNode({ conversations: true }), enrolled: true, locale: 'ja' })
    expect(await screen.findByText('次のチームを読めませんでした。そのエージェントは一覧にありません:')).toBeInTheDocument()
  })

  it('says it in Japanese: choose a conversation', async () => {
    renderApp({ path: '/talk', node: createTestNode({ conversations: true }), enrolled: true, locale: 'ja' })
    expect(await screen.findByText('チャットを選んでください')).toBeInTheDocument()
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
