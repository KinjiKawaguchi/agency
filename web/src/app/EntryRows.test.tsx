import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { I18nProvider } from '../i18n'
import listSample from '../../../testdata/conversation-list.sample.json' with { type: 'json' }
import { heldNode } from '../test/heldNode'
import { renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'
import { PHONE } from './MainNav'
import EntryRows from './EntryRows'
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
  it('has as many requests under the inbox as its badge counts, and a press opens one', async () => {
    renderApp({ path: '/org', enrolled: true })
    const main = await menu()
    const list = await within(main).findByRole('list', { name: /^Inbox, \d+ waiting for your answer$/ })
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

  it('is not there for three rows or fewer', () => {
    draw(3)
    expect(links()).toBe(3)
    expect(screen.queryByRole('button')).not.toBeInTheDocument()
  })

  it('shows the open row wherever it stands, and counts only what is left out', () => {
    draw(6, 4)
    expect(screen.getAllByRole('link').map((link) => link.textContent?.trim())).toEqual(['Row 0', 'Row 1', 'Row 2', 'Row 4'])
    expect(screen.getByRole('link', { current: 'page' })).toHaveTextContent('Row 4')
    expect(screen.getByRole('button', { name: '2 more' })).toBeInTheDocument()
  })

  it('is not there when the open row is the only one beyond the first three', () => {
    draw(4, 3)
    expect(links()).toBe(4)
    expect(screen.queryByRole('button')).not.toBeInTheDocument()
  })

  it('goes when the unfolded rows are down to what is shown anyway', async () => {
    const { rerender } = draw(12)
    await userEvent.click(screen.getByRole('button', { name: '9 more' }))
    rerender(drawing(5))
    expect(screen.getByRole('button', { name: 'Show fewer' })).toBeInTheDocument()
    rerender(drawing(4, 3))
    expect(screen.queryByRole('button')).not.toBeInTheDocument()
    rerender(drawing(2))
    expect(links()).toBe(2)
    expect(screen.queryByRole('button')).not.toBeInTheDocument()
  })

  it('brings ten more at a press, says how many are left, and takes them back once all are there', async () => {
    draw(15)
    expect(links()).toBe(3)
    await userEvent.click(screen.getByRole('button', { name: '12 more' }))
    expect(links()).toBe(13)
    await userEvent.click(screen.getByRole('button', { name: '2 more' }))
    expect(links()).toBe(15)
    await userEvent.click(screen.getByRole('button', { name: 'Show fewer' }))
    expect(links()).toBe(3)
    expect(screen.getByRole('button', { name: '12 more' })).toHaveAttribute('aria-expanded', 'false')
  })
})
