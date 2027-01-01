import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { I18nProvider } from '../i18n'
import listSample from '../../../testdata/conversation-list.sample.json' with { type: 'json' }
import { createApiClient } from '../api/client'
import { flakyNode } from '../test/flakyNode'
import { heldNode } from '../test/heldNode'
import { refreshQueries, renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'
import { PHONE } from './MainNav'
import EntryRows from './EntryRows'
import { linesOf } from './entryRoom'
import type { EntryRow } from './useEntryRows'
import { SidebarProvider } from '../shared/ui/sidebar'
import { playPopovers } from '../test/popovers'
import { warmInbox } from '../test/warmPages'

beforeAll(() => warmInbox())

const complete = { ...listSample, unavailable: [] }
const talkNode = (options: object) => createTestNode({ conversations: true, conversationUnread: true, conversationAnswers: { list: complete }, ...options })
const menu = async (): Promise<HTMLElement> => screen.findByRole('navigation', { name: 'Main menu' })
const rowsUnder = (list: HTMLElement): (string | null)[] => within(list).getAllByRole('link').map((link) => link.getAttribute('title'))

function stubPhone(): void {
  Object.defineProperty(window, 'matchMedia', {
    value: (query: string) => ({ matches: query === PHONE, media: query, addEventListener: () => undefined, removeEventListener: () => undefined }),
    configurable: true,
  })
}

afterEach(() => {
  Reflect.deleteProperty(window, 'matchMedia')
  localStorage.clear()
})

describe('the card of an agent under talk', () => {
  it('opens for a pointer that rests on the row, and there is none on a request under the inbox', async () => {
    playPopovers()
    renderApp({ path: '/org', node: talkNode({ unreadCounts: { 'swe-1': 2 } }), enrolled: true })
    const main = await menu()
    const talk = await within(main).findByRole('list', { name: /^Talk/ })
    const [row] = within(talk).getAllByRole('link')
    fireEvent.pointerEnter(row?.querySelector('.nav-row-name span') as Element, { pointerType: 'mouse' })
    expect(await screen.findByRole('dialog', { name: 'SWE 1' })).toBeInTheDocument()
    const inbox = await within(main).findByRole('list', { name: /^Inbox/ })
    expect(inbox.querySelector('.nav-row-name .contents')).toBeNull()
  })
})

describe('what waits under the entries of the main menu', () => {
  it('opens a pending signature from its place among the requests', async () => {
    const node = createTestNode({ now: new Date('2026-11-24T12:00:00Z'), rootChanges: [{ id: 'join', org: 'acme', receivedAt: '2026-11-24T12:00:00Z', kind: 'addMember', label: 'A new member' }] })
    renderApp({ path: '/org', node, enrolled: true })
    const list = await within(await menu()).findByRole('list', { name: /^Inbox, 4 waiting/ })
    const name = 'Add A new member to the organization'
    const link = within(list).getByRole('link', { name })
    expect(within(list).getAllByRole('link')[0]).toBe(link)
    await userEvent.click(link)
    expect(await within(await screen.findByRole('main')).findByRole('heading', { name })).toBeInTheDocument()
    expect(link).toHaveAttribute('aria-current', 'page')
  })

  it('removes names and marks under Talk when the node refuses the list after a successful read', async () => {
    const agents = complete.agents.map((agent) => ({ ...agent, last: { kind: 'message', at: '2026-11-29T12:01:30Z', state: 'refused' } }))
    const node = talkNode({ conversationAnswers: { list: { ...complete, agents } } })
    let allowed = true
    const client = createApiClient(async (request) => !allowed && request.url.endsWith('/api/conversations')
      ? new Response(JSON.stringify({ error: 'No access' }), { status: 403 })
      : node.handle(request))
    renderApp({ path: '/talk', node, client, enrolled: true })
    const main = within(await menu())
    const rows = await main.findByRole('list', { name: /^Talk/ })
    expect(rows).toHaveTextContent('Lead')
    expect(within(rows).getAllByRole('img', { name: 'A message was not delivered' })).toHaveLength(agents.length)
    allowed = false
    await refreshQueries(['conversations'])
    await waitFor(() => expect(rows).not.toBeInTheDocument())
    expect(main.queryByRole('list', { name: /^Talk/ })).toBeNull()
    expect(screen.queryByRole('img', { name: 'A message was not delivered' })).toBeNull()
  })

  it.each([
    ['expired', false],
    ['refused', true],
  ] as const)('marks an %s last message in both lists independently of unread counts', async (state, conversationUnread) => {
    const agents = complete.agents.map((agent) => agent.talkWith !== 'lead' ? agent : {
      ...agent, last: { kind: 'message', at: '2026-11-29T12:01:30Z', state },
    })
    const node = talkNode({ conversationUnread, unreadCounts: { lead: 3 }, conversationAnswers: { list: { ...complete, agents } } })
    renderApp({ path: '/talk', node, enrolled: true })
    const mark = { name: 'A message was not delivered' }
    expect(await within(await menu()).findByRole('img', mark)).toBeInTheDocument()
    const agentsList = await screen.findByRole('list', { name: 'Agents' })
    const row = within(agentsList).getByRole('img', mark).closest('li') as HTMLElement
    expect(row).toHaveTextContent('Lead')
    expect(row.querySelector('.talk-unread, .talk-ago')).toBeNull()
    expect(within(await menu()).getByRole('link', { name: conversationUnread ? 'Talk, 3 new replies' : 'Talk' })).toBeInTheDocument()
  })

  it('keeps the unread count and shows no delivery warning when a last message has no delivery state', async () => {
    const agents = complete.agents.map((agent) => agent.talkWith !== 'lead' ? agent : {
      ...agent, last: { kind: 'message', at: '2026-11-29T12:01:30Z' },
    })
    const node = talkNode({ unreadCounts: { lead: 3 }, conversationAnswers: { list: { ...complete, agents } } })
    renderApp({ path: '/talk', node, enrolled: true })
    const main = within(await menu())
    expect(await main.findByRole('link', { name: 'Talk, 3 new replies' })).toBeInTheDocument()
    const agentsList = await screen.findByRole('list', { name: 'Agents' })
    const row = within(agentsList).getByRole('link', { name: 'Open the conversation with Lead' }).closest('li')
    expect(row?.querySelector('.talk-unread')).toHaveTextContent('3 new replies')
    expect(screen.queryByRole('img', { name: 'A message was not delivered' })).toBeNull()
  })

  it('has as many requests under the inbox as its badge counts, and a press opens one', async () => {
    renderApp({ path: '/org', enrolled: true })
    const main = await menu()
    const list = await within(main).findByRole('list', { name: /^Inbox, \d+ waiting for you$/ })
    const count = Number(/\d+/.exec(list.getAttribute('aria-label') ?? '')?.[0])
    while (within(list).queryByRole('button', { name: /more$/ })) await userEvent.click(within(list).getByRole('button', { name: /more$/ }))
    expect(rowsUnder(list)).toHaveLength(count)
    const [first] = within(list).getAllByRole('link')
    const name = first?.getAttribute('title') ?? ''
    await userEvent.click(first!)
    expect(await within(main).findByRole('link', { name })).toHaveAttribute('aria-current', 'page')
    expect(await within(await screen.findByRole('main')).findByRole('heading', { name })).toBeInTheDocument()
    expect(within(main).getByRole('link', { name: /^Inbox/ })).toHaveAttribute('aria-current', 'true')
  })

  it('has only the conversations with new replies under talk, each with the node’s count, and marks the one that is open', async () => {
    renderApp({ path: '/org', node: talkNode({ unreadCounts: { lead: 3, 'swe-1': 2 } }), enrolled: true })
    const main = await menu()
    const list = await within(main).findByRole('list', { name: 'Talk, 5 new replies' })
    const links = within(list).getAllByRole('link')
    expect(links).toHaveLength(2)
    expect(links.map((link) => link.querySelector('.sr-only')?.textContent).toSorted()).toEqual(['2 new replies', '3 new replies'])
    for (const link of links) expect(link).not.toHaveAttribute('aria-current')
  })

  it('keeps the row of the conversation that is open, though opening it reads its replies', async () => {
    renderApp({ path: '/org', node: talkNode({ unreadCounts: { lead: 3, 'swe-1': 2 } }), enrolled: true })
    const main = await menu()
    await userEvent.click(await within(main).findByRole('link', { name: 'Lead 3 new replies' }))
    await within(main).findByRole('list', { name: 'Talk, 2 new replies' })
    const open = within(main).getByRole('link', { name: 'Lead' })
    expect(open).toHaveAttribute('aria-current', 'page')
    expect(within(main).getByRole('link', { name: /^Talk/ })).toHaveAttribute('aria-current', 'true')
    await userEvent.click(within(main).getByRole('link', { name: 'Settings' }))
    await waitFor(() => expect(within(main).queryByRole('link', { name: 'Lead' })).not.toBeInTheDocument())
  })

  it('lists the requests in the order of the inbox', async () => {
    renderApp({ path: '/desk', node: createTestNode({ chart: 'sample' }), enrolled: true })
    const list = await within(await menu()).findByRole('list', { name: /^Inbox, 3 waiting/ })
    const cards = await waitFor(() => {
      const found = [...document.querySelectorAll('.inbox-card')].slice(0, 3)
      expect(found).toHaveLength(3)
      return found
    })
    const names = within(list).getAllByRole('link').map((link) => link.getAttribute('title') ?? '')
    cards.forEach((card, at) => expect(card).toHaveTextContent(names[at] ?? 'no row'))
  })

  it('has none while the teams are read', async () => {
    const node = createTestNode()
    const { client, release } = heldNode(node, [/\/teams\/app\/view$/])
    renderApp({ path: '/org', node, client, enrolled: true })
    const main = await menu()
    await waitFor(() => expect(main.querySelector('.skeleton-count')).not.toBeNull())
    expect(within(main).queryByRole('list', { name: /^Inbox/ })).not.toBeInTheDocument()
    await act(() => release())
    expect(await within(main).findByRole('list', { name: /^Inbox, \d+ waiting/ })).toBeInTheDocument()
  })

  it('has the rows of the teams that were read while another is still asked, with the rest of their room under them', async () => {
    localStorage.setItem('agency.menu.lines.desk', '5')
    const node = createTestNode()
    const { client, release } = heldNode(node, [/\/teams\/site\/view$/])
    renderApp({ path: '/org', node, client, enrolled: true })
    const main = await menu()
    const list = await within(main).findByRole('list', { name: /^Inbox/ })
    const names = rowsUnder(list)
    const room = () => main.querySelector('[data-slot=sidebar-menu-sub-room]')
    expect(main.querySelector('.skeleton-count')).not.toBeNull()
    expect(list.children.length).toBeLessThan(5)
    expect(list.children.length + (room()?.children.length ?? 0)).toBe(5)
    // Nothing is kept for the next visit before every team has said what it has.
    expect(localStorage.getItem('agency.menu.lines.desk')).toBe('5')
    await act(() => release())
    const whole = await within(main).findByRole('list', { name: /^Inbox, \d+ waiting/ })
    expect(rowsUnder(whole)).toEqual(names)
    expect(room()).toBeNull()
  })

  it('has no signature alone before a request was read, which would push it from its place', async () => {
    const node = createTestNode({ rootChanges: [{ id: 'join', org: 'acme', receivedAt: '2026-11-24T12:00:00Z', kind: 'addMember', label: 'A new member' }] })
    const { client, release } = heldNode(node, [/\/teams\/app\/view$/])
    renderApp({ path: '/org', node, client, enrolled: true })
    const main = await menu()
    await waitFor(() => expect(main.querySelector('.skeleton-count')).not.toBeNull())
    expect(within(main).queryByRole('list', { name: /^Inbox/ })).not.toBeInTheDocument()
    await act(() => release())
    const list = await within(main).findByRole('list', { name: /^Inbox, 4 waiting/ })
    expect(within(list).getByRole('link', { name: 'Add A new member to the organization' })).toBeInTheDocument()
  })

  describe('the room of the rows while they are read', () => {
    const room = (main: HTMLElement) => main.querySelector('[data-slot=sidebar-menu-sub-room]')
    /** The menu while the requests of one team are held back. */
    const drawHeld = async (options: object = {}) => {
      const node = createTestNode(options)
      const { client, release } = heldNode(node, [/\/teams\/app\/view$/])
      const { unmount } = renderApp({ path: '/org', node, client, enrolled: true })
      const main = await menu()
      await waitFor(() => expect(main.querySelector('.skeleton-count')).not.toBeNull())
      return { main, release, unmount }
    }

    it('is held under the inbox on a first visit, with nothing to read or press in it, and goes when the rows are here', async () => {
      const { main, release } = await drawHeld()
      expect(room(main)?.children).toHaveLength(3)
      expect(room(main)).toHaveAttribute('aria-hidden', 'true')
      await act(() => release())
      const list = await within(main).findByRole('list', { name: /^Inbox, \d+ waiting/ })
      expect(room(main)).toBeNull()
      // The rows take the room at once: they do not grow into it.
      expect(list.parentElement?.className).not.toContain('starting:grid-rows-[0fr]')
    })

    it('is what the rows took the last time', async () => {
      localStorage.setItem('agency.menu.lines.desk', '1')
      const { main, release } = await drawHeld()
      expect(room(main)?.children).toHaveLength(1)
      await act(() => release())
      const list = await within(main).findByRole('list', { name: /^Inbox, \d+ waiting/ })
      await waitFor(() => expect(localStorage.getItem('agency.menu.lines.desk')).toBe(String(list.children.length)))
    })

    it('is held for nothing where nothing stood, and what comes then grows into its place', async () => {
      localStorage.setItem('agency.menu.lines.desk', '0')
      const { main, release } = await drawHeld()
      expect(room(main)).toBeNull()
      await act(() => release())
      const list = await within(main).findByRole('list', { name: /^Inbox, \d+ waiting/ })
      expect(list.parentElement?.className).toContain('starting:grid-rows-[0fr]')
    })

    it('is that of a first visit where what is kept is not a number of lines', async () => {
      localStorage.setItem('agency.menu.lines.desk', 'many')
      const { main } = await drawHeld()
      expect(room(main)?.children).toHaveLength(3)
    })

    it('is never more than the rows can take', async () => {
      localStorage.setItem('agency.menu.lines.desk', '9')
      const { main } = await drawHeld()
      expect(room(main)?.children).toHaveLength(7)
    })

    it('stays for the visit under the rows that are there while a team cannot be read, and the next holds what they took', async () => {
      localStorage.setItem('agency.menu.lines.desk', '5')
      const { client } = flakyNode([{ match: '/teams/site/view' }])
      renderApp({ path: '/org', client, enrolled: true })
      const main = await menu()
      const list = await within(main).findByRole('list', { name: /^Inbox, .*cannot be read/ }, { timeout: 8000 })
      expect(list.children.length).toBeLessThan(5)
      expect(list.children.length + (room(main)?.children.length ?? 0)).toBe(5)
      expect(localStorage.getItem('agency.menu.lines.desk')).toBe(String(list.children.length))
    })

    it('stays whole while no team can be read', async () => {
      localStorage.setItem('agency.menu.lines.desk', '2')
      const { client } = flakyNode([{ match: '/view' }])
      renderApp({ path: '/org', client, enrolled: true })
      const main = await menu()
      await within(main).findByRole('link', { name: /^Inbox, .*cannot be read/ }, { timeout: 8000 })
      expect(room(main)?.children).toHaveLength(2)
    })

    it('does not come back when a later read fails, once every part was read', async () => {
      localStorage.setItem('agency.menu.lines.desk', '5')
      const node = createTestNode()
      let isDown = false
      const down = () => new Response(JSON.stringify({ error: 'down' }), { status: 503, headers: { 'content-type': 'application/json' } })
      const client = createApiClient(async (request) => (isDown && new URL(request.url, 'http://mock.local').pathname === '/api/me' ? down() : node.handle(request)))
      renderApp({ path: '/org', node, client, enrolled: true })
      const main = await menu()
      const list = await within(main).findByRole('list', { name: /^Inbox, \d+ waiting/ })
      const lines = list.children.length
      expect(lines).toBeLessThan(5)
      expect(room(main)).toBeNull()
      isDown = true
      await refreshQueries(['me'])
      const later = await within(main).findByRole('list', { name: /^Inbox, .*cannot be read/ })
      expect(later.children).toHaveLength(lines)
      expect(room(main)).toBeNull()
    })

    it('is not held at every visit for a team that no node runs', async () => {
      localStorage.setItem('agency.menu.lines.desk', '5')
      const visit = async () => {
        const { client } = flakyNode([{ match: '/teams/site/view', status: 404 }])
        const { unmount } = renderApp({ path: '/org', client, enrolled: true })
        const main = await menu()
        await within(main).findByRole('list', { name: /^Inbox, .*cannot be read/ }, { timeout: 8000 })
        const lines = room(main)?.children.length
        unmount()
        return lines
      }
      await visit()
      expect(await visit()).toBeUndefined()
    })

    it('counts no line for a conversation that is open with nothing new', async () => {
      renderApp({ path: '/talk/acme/app/lead', node: talkNode({ unreadCounts: { 'swe-1': 2 } }), enrolled: true })
      const list = await within(await menu()).findByRole('list', { name: 'Talk, 2 new replies' })
      expect(within(list).getAllByRole('link')).toHaveLength(2)
      await waitFor(() => expect(localStorage.getItem('agency.menu.lines.talk')).toBe('1'))
    })
  })

  it('has no rows in the bar of a phone', async () => {
    stubPhone()
    renderApp({ path: '/org', enrolled: true })
    const main = await menu()
    await within(main).findByRole('link', { name: /^Inbox, \d+ waiting/ })
    expect(main.querySelector('[data-slot=sidebar-menu-sub]')).toBeNull()
  })

  it('cannot be reached in the folded menu', async () => {
    localStorage.setItem('agency.menu', 'folded')
    renderApp({ path: '/org', enrolled: true })
    const main = await menu()
    await waitFor(() => expect(main.querySelector('[data-slot=sidebar-menu-sub]')).not.toBeNull())
    expect(main.querySelector('[data-slot=sidebar-menu-sub]')?.closest('[inert]')).not.toBeNull()
  })

  it('leaves the entry to say which page is open in the folded menu', async () => {
    localStorage.setItem('agency.menu', 'folded')
    renderApp({ path: '/talk/acme/app/lead', node: talkNode({ unreadCounts: { 'swe-1': 2 } }), enrolled: true })
    const main = await menu()
    await waitFor(() => expect(main.querySelector('[data-slot=sidebar-menu-sub-button][data-active]')).not.toBeNull())
    expect(within(main).getByRole('link', { name: /^Talk/ })).toHaveAttribute('aria-current', 'page')
  })

  it('says the team of two agents that have one name, and of no other', async () => {
    const [first, second, ...rest] = complete.agents
    const list = { ...complete, agents: [{ ...first, label: 'Lead', teamLabel: 'App' }, { ...second, label: 'Lead', teamLabel: 'Web' }, ...rest] }
    const unreadCounts = Object.fromEntries(complete.agents.map((agent) => [agent.talkWith, 1]))
    renderApp({ path: '/org', node: talkNode({ conversationAnswers: { list }, unreadCounts }), enrolled: true })
    const rows = within(await within(await menu()).findByRole('list', { name: /^Talk, / })).getAllByRole('link')
    expect(rows.slice(0, 2).map((row) => row.querySelector('.nav-row-name')?.textContent)).toEqual(['Lead App', 'Lead Web'])
    expect(rows.slice(0, 2).map((row) => row.querySelector('.nav-row-name small')?.textContent)).toEqual(['App', 'Web'])
    expect(rows.length).toBeGreaterThan(2)
    expect(rows.slice(2).filter((row) => row.querySelector('small') !== null)).toEqual([])
  })

  it('says the team when another agent of the same name has no sidebar row', async () => {
    const [first, second, ...rest] = complete.agents
    const list = { ...complete, agents: [{ ...first, label: 'Lead', teamLabel: 'App' }, { ...second, label: 'Lead', team: 'web', teamLabel: 'Web' }, ...rest] }
    const unreadCounts = Object.fromEntries(complete.agents.slice(0, 1).map((agent) => [agent.talkWith, 1]))
    renderApp({ path: '/org', node: talkNode({ conversationAnswers: { list }, unreadCounts }), enrolled: true })
    const rows = within(await within(await menu()).findByRole('list', { name: /^Talk, / })).getAllByRole('link')
    expect(rows[0]?.querySelector('.nav-row-name small')).toHaveTextContent('App')
    expect(rows.some((row) => row.querySelector('.nav-row-name small')?.textContent === 'Web')).toBe(false)
  })
})

describe('the last row under an entry', () => {
  const rowsOf = (count: number, open?: number): EntryRow[] => Array.from({ length: count }, (_, at) => ({ key: String(at), name: `Row ${at}`, title: `Row ${at}`, link: <a href={`#${at}`} />, isOpen: at === open }))
  const drawing = (count: number, open?: number) => (
    <I18nProvider initial="en">
      <SidebarProvider open onOpenChange={() => undefined}>
        <EntryRows label="Inbox" rows={rowsOf(count, open)} />
      </SidebarProvider>
    </I18nProvider>
  )
  const draw = (count: number, open?: number) => render(drawing(count, open))
  const links = () => screen.getAllByRole('link').length

  // The room under an entry is held by this count, so it is asked of the rows as they are drawn.
  it.each([[0], [2], [5], [6], [6, 5], [7, 1], [7, 5], [8, 6], [14, 13]])('takes the lines that the room counts: %i rows, the open one at %s', (count, open?: number) => {
    const { container } = draw(count, open)
    expect(linesOf(rowsOf(count, open))).toBe(container.querySelectorAll('li').length)
  })

  it('is not there for five rows or fewer', () => {
    draw(5)
    expect(links()).toBe(5)
    expect(screen.queryByRole('button')).not.toBeInTheDocument()
  })

  it('shows the open row wherever it stands, and counts only what is left out', () => {
    draw(8, 6)
    expect(screen.getAllByRole('link').map((link) => link.textContent?.trim())).toEqual(['Row 0', 'Row 1', 'Row 2', 'Row 3', 'Row 4', 'Row 6'])
    expect(screen.getByRole('link', { current: 'page' })).toHaveTextContent('Row 6')
    expect(screen.getByRole('button', { name: '2 more' })).toBeInTheDocument()
  })

  it('is not there when the open row is the only one beyond the first five', () => {
    draw(6, 5)
    expect(links()).toBe(6)
    expect(screen.queryByRole('button')).not.toBeInTheDocument()
  })

  it('brings all the rest at one press, goes with it, and leaves the keyboard on the first row it brought', async () => {
    draw(20)
    expect(links()).toBe(5)
    await userEvent.click(screen.getByRole('button', { name: '15 more' }))
    expect(links()).toBe(20)
    expect(screen.queryByRole('button')).not.toBeInTheDocument()
    expect(screen.getByRole('link', { name: 'Row 5' })).toHaveFocus()
  })

  it('takes no focus when rows come by themselves after that press', async () => {
    const { rerender } = draw(8)
    await userEvent.click(screen.getByRole('button', { name: '3 more' }))
    screen.getByRole('link', { name: 'Row 0' }).focus()
    rerender(drawing(9))
    expect(links()).toBe(9)
    expect(screen.getByRole('link', { name: 'Row 0' })).toHaveFocus()
  })
})
