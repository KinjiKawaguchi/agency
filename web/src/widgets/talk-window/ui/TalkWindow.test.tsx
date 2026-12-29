import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { FIRST, parseState, serializeState, type WindowState } from '../model/windowState'
import { warmInbox } from '@/test/warmPages'
import { PROPOSAL_OPEN } from '@/test/views'
import { agentList } from './parts'

// The list is here before a name is pressed, as it is once the window has stood for a moment: ListArrives.test.tsx has it come late.
beforeAll(() => Promise.all([warmInbox(), agentList.load()]))

const KEY = 'agency.talk.window.alice'
const LEAD = { org: 'acme', team: 'app', talkWith: 'lead' }
const OPEN_LEAD: WindowState = { ...FIRST, presence: 'open', place: LEAD }

const nodeWith = (options: Parameters<typeof createTestNode>[0] = {}) => createTestNode({ conversations: true, ...options })
const keep = (state: WindowState): void => window.localStorage.setItem(KEY, serializeState(state))
const kept = (): WindowState => parseState(window.localStorage.getItem(KEY))
const frame = () => screen.findByRole('complementary', { name: 'Talk' })
const noFrame = () => expect(screen.queryByRole('complementary', { name: 'Talk' })).not.toBeInTheDocument()
const tab = () => screen.findByRole('button', { name: 'Talk' })

/** A browser whose window is as wide as the queries asked for say. */
function stubMatchMedia(matching: readonly string[]): void {
  Object.defineProperty(window, 'matchMedia', {
    value: (query: string) => ({ matches: matching.includes(query), media: query, addEventListener: () => undefined, removeEventListener: () => undefined }),
    configurable: true,
  })
}

/** A node and a client that says which calls were made. */
function watched(options: Parameters<typeof createTestNode>[0] = {}) {
  const node = nodeWith(options)
  const calls: string[] = []
  const client = createApiClient((request) => {
    calls.push(`${request.method} ${new URL(request.url, 'http://mock.local').pathname}`)
    return node.handle(request)
  })
  return { node, client, calls }
}

beforeAll(() => {
  // jsdom has no pointer events: a mouse event stands in, which carries the same positions.
  if (typeof window.PointerEvent === 'undefined') Object.defineProperty(window, 'PointerEvent', { value: class extends MouseEvent {}, configurable: true })
})

afterEach(() => {
  Reflect.deleteProperty(window, 'matchMedia')
  Reflect.deleteProperty(window, 'IntersectionObserver')
  document.documentElement.removeAttribute('data-talk-docked')
  vi.restoreAllMocks()
})

describe('the window on a page', () => {
  it('is a tab that says "Talk" on a device that has not used it; opening it offers the conversations, and choosing one opens it', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/desk', node: nodeWith(), enrolled: true })
    noFrame()
    await user.click(await tab())
    const window = await frame()
    expect(await within(window).findByRole('heading', { name: 'Choose a conversation' })).toBeInTheDocument()
    await user.click(await within(window).findByRole('button', { name: 'Open the conversation with Lead' }))
    expect(await within(window).findByRole('textbox', { name: 'Message to Lead' })).toBeInTheDocument()
    // The head names the other party and its team, and its name is the way to choose another conversation.
    expect(within(window).getByRole('button', { name: 'Lead Team App' })).toHaveAttribute('title', 'Choose a conversation')
    expect(kept()).toMatchObject({ presence: 'open', layout: 'floating', place: LEAD })
    // The window has its own head: the conversation draws none of the page's (no title of the page, no link to the org).
    expect(within(window).queryByRole('heading', { level: 1 })).not.toBeInTheDocument()
    expect(within(window).queryByRole('link', { name: 'See in the org' })).not.toBeInTheDocument()
  })

  it('offers the agents by their team’s name and does not ask for the org’s chart, which is the page’s to read', async () => {
    keep({ ...FIRST, presence: 'open' })
    const { node, client, calls } = watched({ chart: 'sample' })
    renderApp({ path: '/desk', node, client, enrolled: true })
    const lead = await within(await frame()).findByRole('button', { name: 'Open the conversation with Lead' })
    expect(within(lead).getByText('App')).toBeInTheDocument()
    expect(calls.filter((call) => call.endsWith('/chart'))).toEqual([])
  })

  it('does not ask for the org’s chart for the open conversation either, nor does the menu', async () => {
    keep(OPEN_LEAD)
    const { node, client, calls } = watched({ chart: 'sample' })
    renderApp({ path: '/desk', node, client, enrolled: true })
    expect(await within(await frame()).findByRole('list', { name: 'Conversation with Lead' })).toBeInTheDocument()
    expect(calls.filter((call) => call.endsWith('/chart'))).toEqual([])
  })

  it('opens the choice from the other party’s name, and goes back to the conversation from there', async () => {
    const user = userEvent.setup()
    keep(OPEN_LEAD)
    renderApp({ path: '/desk', node: nodeWith(), enrolled: true })
    const window = await frame()
    await user.click(await within(window).findByRole('button', { name: 'Lead Team App' }))
    expect(within(window).getByRole('heading', { name: 'Choose a conversation' })).toBeInTheDocument()
    await user.click(within(window).getByRole('button', { name: 'Back' }))
    expect(await within(window).findByRole('textbox', { name: 'Message to Lead' })).toBeInTheDocument()
  })

  it('shows the conversation of the agent that was chosen, which the node may not have (it says so), and chooses another from it', async () => {
    const user = userEvent.setup()
    keep(OPEN_LEAD)
    renderApp({ path: '/desk', node: nodeWith(), enrolled: true })
    const window = await frame()
    await user.click(await within(window).findByRole('button', { name: 'Lead Team App' }))
    await user.click(await within(window).findByRole('button', { name: 'Open the conversation with SWE 1' }))
    expect(await within(window).findByRole('button', { name: 'SWE 1 Team App' })).toBeInTheDocument()
    expect(kept().place).toEqual({ org: 'acme', team: 'app', talkWith: 'swe-1' })
    await user.click(within(window).getByRole('button', { name: 'SWE 1 Team App' }))
    await user.click(await within(window).findByRole('button', { name: 'Open the conversation with Lead' }))
    expect(await within(window).findByRole('textbox', { name: 'Message to Lead' })).toBeInTheDocument()
  })

  it('is the choice alone, with no way back, while no conversation is kept', async () => {
    const user = userEvent.setup()
    keep({ ...FIRST, presence: 'open' })
    renderApp({ path: '/desk', node: nodeWith(), enrolled: true })
    const window = await frame()
    expect(within(window).getByRole('heading', { name: 'Choose a conversation' })).toBeInTheDocument()
    expect(within(window).queryByRole('button', { name: 'Back' })).not.toBeInTheDocument()
    await user.click(await within(window).findByRole('button', { name: 'Open the conversation with Lead' }))
    expect(await within(window).findByRole('textbox', { name: 'Message to Lead' })).toBeInTheDocument()
  })

  it('is on no page of an account the node has no conversations for', async () => {
    renderApp({ path: PROPOSAL_OPEN, node: createTestNode(), enrolled: true })
    await screen.findByRole('heading', { level: 2, name: 'Add a second frontend agent' })
    noFrame()
    expect(screen.queryByRole('button', { name: 'Talk' })).not.toBeInTheDocument()
  })

  it('is hidden on the talk page, which has the conversation itself, and comes back with the page left', async () => {
    keep(OPEN_LEAD)
    const { history } = renderApp({ path: '/desk', node: nodeWith(), enrolled: true })
    await frame()
    await act(async () => history.push('/talk/acme/app/lead'))
    await screen.findByRole('list', { name: 'Conversation with Lead' })
    noFrame()
    expect(screen.queryByRole('button', { name: 'Talk' })).not.toBeInTheDocument()
    // The same conversation is not drawn twice.
    expect(screen.getAllByRole('textbox', { name: 'Message to Lead' })).toHaveLength(1)
    await act(async () => history.push('/desk'))
    expect(await within(await frame()).findByRole('textbox', { name: 'Message to Lead' })).toBeInTheDocument()
  })
})

describe('what the window keeps', () => {
  it('keeps its conversation, how it is shown and its draft over a page change', async () => {
    const user = userEvent.setup()
    keep(OPEN_LEAD)
    const { history } = renderApp({ path: '/desk', node: nodeWith(), enrolled: true })
    const window = await frame()
    await user.click(await within(window).findByRole('button', { name: 'Dock to the side' }))
    await user.type(await within(window).findByRole('textbox', { name: 'Message to Lead' }), 'is the build green')
    await act(async () => history.push('/settings'))
    await screen.findByRole('heading', { level: 1, name: 'Settings' })
    const after = await frame()
    expect(after).toHaveClass('is-docked')
    expect(within(after).getByRole('button', { name: 'Lead Team App' })).toBeInTheDocument()
    expect(within(after).getByRole('textbox', { name: 'Message to Lead' })).toHaveValue('is the build green')
    expect(document.documentElement).toHaveAttribute('data-talk-docked')
  })

  it('keeps what was written when it is minimized and opened again', async () => {
    const user = userEvent.setup()
    keep(OPEN_LEAD)
    renderApp({ path: '/desk', node: nodeWith(), enrolled: true })
    await user.type(await within(await frame()).findByRole('textbox', { name: 'Message to Lead' }), 'one more thing')
    await user.click(screen.getByRole('button', { name: 'Minimize' }))
    await user.click(await screen.findByRole('button', { name: 'Lead Team App' }))
    expect(await within(await frame()).findByRole('textbox', { name: 'Message to Lead' })).toHaveValue('one more thing')
  })

  it('keeps a draft of the page and one of the window together, when each is written while the other is open', async () => {
    const user = userEvent.setup()
    keep(OPEN_LEAD)
    const first = renderApp({ path: PROPOSAL_OPEN, node: nodeWith(), enrolled: true })
    const field = await within(await frame()).findByRole('textbox', { name: 'Message to Lead' })
    await user.click(await screen.findByRole('checkbox', { name: /Reject/ }))
    await user.type(screen.getByRole('textbox', { name: /^Comment/ }), 'Not this quarter.')
    await user.type(field, 'one more thing')
    await user.type(screen.getByRole('textbox', { name: /^Comment/ }), ' Later.')
    first.unmount()
    renderApp({ path: PROPOSAL_OPEN, node: nodeWith(), enrolled: true })
    expect(await screen.findByRole('textbox', { name: /^Comment/ })).toHaveValue('Not this quarter. Later.')
    expect(await within(await frame()).findByRole('textbox', { name: 'Message to Lead' })).toHaveValue('one more thing')
  })

  it('stays closed once it was closed, over a new visit too', async () => {
    const user = userEvent.setup()
    keep(OPEN_LEAD)
    const first = renderApp({ path: '/desk', node: nodeWith(), enrolled: true })
    await user.click(await within(await frame()).findByRole('button', { name: 'Close' }))
    noFrame()
    first.unmount()
    renderApp({ path: '/settings', node: nodeWith(), enrolled: true })
    await tab()
    noFrame()
    // Opening it again opens the conversation it had.
    await user.click(await tab())
    expect(await within(await frame()).findByRole('textbox', { name: 'Message to Lead' })).toBeInTheDocument()
  })

  it('comes back as it was left on a new visit: open, docked, with its conversation', async () => {
    keep({ ...OPEN_LEAD, layout: 'docked' })
    renderApp({ path: '/settings', node: nodeWith(), enrolled: true })
    const window = await frame()
    expect(window).toHaveClass('is-docked')
    expect(await within(window).findByRole('textbox', { name: 'Message to Lead' })).toBeInTheDocument()
  })

  it('docked, is a sidebar: its edge makes it wider with the keys, the page leaves it that room, the width is kept, and Enter on the edge minimizes it', async () => {
    const user = userEvent.setup()
    window.innerWidth = 2000
    keep({ ...OPEN_LEAD, layout: 'docked' })
    renderApp({ path: '/settings', node: nodeWith(), enrolled: true })
    const window_ = await frame()
    const edge = within(window_).getByRole('separator', { name: 'Width of Talk' })
    expect(edge).toHaveAttribute('aria-valuenow', '330')
    expect(window_.style.width).toBe('330px')
    edge.focus()
    await user.keyboard('{ArrowLeft}{ArrowLeft}')
    expect(window_.style.width).toBe('362px')
    expect(document.documentElement.style.getPropertyValue('--talk-docked-w')).toBe('362px')
    expect(JSON.parse(window.localStorage.getItem('agency.sidebar.talk') ?? '{}')).toMatchObject({ width: 362 })
    await user.keyboard('{Enter}')
    expect(kept().presence).toBe('minimized')
    expect(within(window_).queryByRole('separator', { name: 'Width of Talk' })).toBeNull()
  })

  it('floating, has no sidebar edge', async () => {
    keep(OPEN_LEAD)
    renderApp({ path: '/settings', node: nodeWith(), enrolled: true })
    expect(within(await frame()).queryByRole('separator', { name: 'Width of Talk' })).toBeNull()
  })

  it('does not take the keyboard from the page when it is found open', async () => {
    keep(OPEN_LEAD)
    renderApp({ path: '/desk', node: nodeWith(), enrolled: true })
    const window = await frame()
    expect(window).not.toHaveFocus()
  })

  it('keeps the account’s state apart from another account’s, and nothing of it leaves the browser', async () => {
    const { calls, node, client } = watched()
    keep(OPEN_LEAD)
    window.localStorage.setItem('agency.talk.window.bob', serializeState({ ...FIRST, presence: 'minimized', place: LEAD }))
    renderApp({ path: '/desk', node, client, enrolled: true })
    await frame()
    expect(calls.filter((call) => call.startsWith('POST') || call.startsWith('PUT')).filter((call) => /window/i.test(call))).toEqual([])
  })
})

describe('the states of the window', () => {
  it('docks beside the page and floats again, with the word of the button saying what it does next', async () => {
    const user = userEvent.setup()
    keep(OPEN_LEAD)
    renderApp({ path: '/desk', node: nodeWith(), enrolled: true })
    const window = await frame()
    expect(window).toHaveClass('is-floating')
    await user.click(within(window).getByRole('button', { name: 'Dock to the side' }))
    expect(window).toHaveClass('is-docked')
    expect(document.documentElement).toHaveAttribute('data-talk-docked')
    expect(kept().layout).toBe('docked')
    await user.click(within(window).getByRole('button', { name: 'Float' }))
    expect(window).toHaveClass('is-floating')
    expect(document.documentElement).not.toHaveAttribute('data-talk-docked')
  })

  it('minimizes to its head, with the other party’s name and the replies of that conversation not read, and opens as it was', async () => {
    const user = userEvent.setup()
    const { node, client, calls } = watched({ conversationUnread: true, unreadCounts: { lead: 3, 'swe-1': 5 } })
    keep({ ...OPEN_LEAD, layout: 'docked', presence: 'minimized' })
    renderApp({ path: '/desk', node, client, enrolled: true })
    const window = await frame()
    expect(window).toHaveClass('is-minimized')
    const name = await within(window).findByRole('button', { name: 'Lead 3 new replies Team App' })
    expect(name).toHaveAttribute('title', 'Expand')
    // Minimized, the window is its head alone: no conversation, no buttons that dock or minimize, and no pill at the bottom right.
    expect(within(window).queryByRole('textbox')).not.toBeInTheDocument()
    expect(within(window).queryByRole('button', { name: /Minimize|Dock to the side|Float/ })).not.toBeInTheDocument()
    expect(document.querySelector('.tw-pill')).toBeNull()
    // A minimized docked window leaves the page its room.
    expect(document.documentElement).not.toHaveAttribute('data-talk-docked')
    // A reply that is not on the screen is not read: nothing is marked while the window is minimized.
    await new Promise((resolve) => setTimeout(resolve, 50))
    expect(calls.filter((call) => call.endsWith('/read'))).toEqual([])
    await user.click(name)
    expect(window).not.toHaveClass('is-minimized')
    expect(window).toHaveClass('is-docked')
    expect(await within(window).findByRole('textbox', { name: 'Message to Lead' })).toBeInTheDocument()
    // Once it is on the screen, it is read, and the node moves the mark.
    await waitFor(() => expect(calls).toContain('POST /api/orgs/acme/teams/app/conversations/lead/read'))
  })

  it('minimizes in place: the head stays where the window’s top was, as wide, and opens again at the same size from "Expand"', async () => {
    const user = userEvent.setup()
    const made = { width: 420, height: 500 }
    keep({ ...OPEN_LEAD, position: { right: 120, bottom: 80 }, size: made })
    renderApp({ path: '/desk', node: nodeWith(), enrolled: true })
    const window = await frame()
    expect(window).toHaveStyle({ right: '120px', bottom: '80px', width: '420px', height: '500px' })
    await user.click(within(window).getByRole('button', { name: 'Minimize' }))
    expect(window).toHaveClass('is-minimized')
    expect(window).toHaveStyle({ right: '120px', top: `${globalThis.innerHeight - 80 - 500}px`, width: '420px' })
    expect(window.style.height).toBe('')
    expect(kept()).toMatchObject({ presence: 'minimized', position: { right: 120, bottom: 80 }, size: made })
    await user.click(within(window).getByRole('button', { name: 'Expand' }))
    expect(window).toHaveStyle({ right: '120px', bottom: '80px', width: '420px', height: '500px' })
    expect(kept().presence).toBe('open')
  })

  it('names the tab by the word alone, with no count, when it was closed', async () => {
    keep({ ...OPEN_LEAD, presence: 'closed' })
    renderApp({ path: '/desk', node: nodeWith({ conversationUnread: true, unreadCounts: { lead: 3 } }), enrolled: true })
    expect(await tab()).toHaveTextContent(/^Talk$/)
  })

  it('does not count what the node does not count', async () => {
    keep({ ...OPEN_LEAD, presence: 'minimized' })
    renderApp({ path: '/desk', node: nodeWith(), enrolled: true })
    expect(await within(await frame()).findByRole('button', { name: 'Lead Team App' })).toBeInTheDocument()
    expect(document.querySelector('.tw-count')).toBeNull()
  })

  it('minimizes and closes from its head, and the keyboard goes to what opens it again', async () => {
    const user = userEvent.setup()
    keep(OPEN_LEAD)
    renderApp({ path: '/desk', node: nodeWith(), enrolled: true })
    const window = await frame()
    await user.click(await within(window).findByRole('button', { name: 'Minimize' }))
    const expand = within(window).getByRole('button', { name: 'Expand' })
    await waitFor(() => expect(expand).toHaveFocus())
    expect(kept().presence).toBe('minimized')
    // Escape does not close a minimized window.
    await user.keyboard('{Escape}')
    expect(kept().presence).toBe('minimized')
    await user.keyboard('{Enter}')
    await waitFor(() => expect(window).toHaveFocus())
    expect(kept().presence).toBe('open')
    await user.click(await within(window).findByRole('button', { name: 'Close' }))
    expect(await tab()).toHaveFocus()
    expect(kept().presence).toBe('closed')
  })

  it('closes with Escape, from the conversation and from the choice', async () => {
    const user = userEvent.setup()
    keep(OPEN_LEAD)
    renderApp({ path: '/desk', node: nodeWith(), enrolled: true })
    const window = await frame()
    await within(window).findByRole('textbox', { name: 'Message to Lead' })
    await user.keyboard('{Escape}')
    await waitFor(() => noFrame())
    expect(kept().presence).toBe('closed')
    await user.click(await tab())
    await user.click(await within(await frame()).findByRole('button', { name: 'Lead Team App' }))
    await user.keyboard('{Escape}')
    await waitFor(() => noFrame())
  })

  it('does not close on an Escape pressed in a field of the page, which is that field’s', async () => {
    const user = userEvent.setup()
    keep(OPEN_LEAD)
    renderApp({ path: '/desk', node: nodeWith(), enrolled: true })
    await within(await frame()).findByRole('textbox', { name: 'Message to Lead' })
    await waitFor(() => expect(screen.getByRole('searchbox', { name: 'Search requests' })).toBeEnabled())
    await user.click(await screen.findByRole('searchbox', { name: 'Search requests' }))
    await user.keyboard('{Escape}')
    await frame()
    expect(kept().presence).toBe('open')
  })

  it('does not close on an Escape that something inside it already took', async () => {
    keep(OPEN_LEAD)
    renderApp({ path: '/desk', node: nodeWith(), enrolled: true })
    const box = await within(await frame()).findByRole('textbox', { name: 'Message to Lead' })
    const taken = new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })
    taken.preventDefault()
    box.dispatchEvent(taken)
    await frame()
    expect(kept().presence).toBe('open')
  })
})

describe('"Talk to" on another page', () => {
  const agentOf = { org: 'acme', team: 'app', teamLabel: 'App', talkWith: 'lead', label: 'App lead', orgAgent: 'app-lead', isAwaitingReply: false }
  const orgNode = () => nodeWith({ chart: 'sample', conversationAnswers: { list: { agents: [agentOf], unavailable: [] } } })

  it('opens the conversation in the window and leaves the page where it is', async () => {
    const user = userEvent.setup()
    const { history } = renderApp({ path: '/org', node: orgNode(), enrolled: true })
    const link = await screen.findByRole('link', { name: 'Talk to App lead' })
    const page = history.location.pathname
    await user.click(link)
    const window = await frame()
    expect(await within(window).findByRole('textbox', { name: 'Message to Lead' })).toBeInTheDocument()
    expect(history.location.pathname).toBe(page)
    expect(kept()).toMatchObject({ presence: 'open', place: LEAD })
  })

  it('opens it from a tab, a minimized window and the choice alike', async () => {
    const user = userEvent.setup()
    keep({ ...FIRST, presence: 'minimized', place: { org: 'acme', team: 'web', talkWith: 'designer' } })
    renderApp({ path: '/org', node: orgNode(), enrolled: true })
    await user.click(await screen.findByRole('link', { name: 'Talk to App lead' }))
    expect(await within(await frame()).findByRole('textbox', { name: 'Message to Lead' })).toBeInTheDocument()
  })

  it('is a link to the conversation’s page for a click that asks for another tab', async () => {
    renderApp({ path: '/org', node: orgNode(), enrolled: true })
    const link = await screen.findByRole('link', { name: 'Talk to App lead' })
    expect(link).toHaveAttribute('href', '/talk/acme/app/lead')
    fireEvent.click(link, { ctrlKey: true })
    fireEvent.click(link, { metaKey: true })
    fireEvent.click(link, { button: 1 })
    noFrame()
    expect(kept().presence).toBe('closed')
  })
})

describe('moving the window', () => {
  const head = async (): Promise<HTMLElement> => (await frame()).querySelector('.tw-head') as HTMLElement

  it('follows the pointer by its head, and stays where it is let go, over a page change too', async () => {
    keep(OPEN_LEAD)
    const { history } = renderApp({ path: '/desk', node: nodeWith(), enrolled: true })
    const grip = await head()
    fireEvent.pointerDown(grip, { button: 0, clientX: 600, clientY: 400, pointerId: 1 })
    fireEvent.pointerMove(grip, { clientX: 500, clientY: 300, pointerId: 1 })
    // Held: it is where the pointer is, and the dotted outline is where it was.
    expect((await frame()).style.right).toBe('116px')
    expect(document.querySelector('.tw-ghost')).toHaveStyle({ right: '16px', bottom: '16px' })
    fireEvent.pointerUp(grip, { clientX: 500, clientY: 300, pointerId: 1 })
    expect(document.querySelector('.tw-ghost')).toBeNull()
    expect(kept().position).toEqual({ right: 116, bottom: 116 })
    await act(async () => history.push('/settings'))
    await screen.findByRole('heading', { level: 1, name: 'Settings' })
    expect(await frame()).toHaveStyle({ right: '116px', bottom: '116px' })
  })

  it('is not moved by a press on one of its buttons, and cannot be let go outside the screen', async () => {
    keep(OPEN_LEAD)
    renderApp({ path: '/desk', node: nodeWith(), enrolled: true })
    const grip = await head()
    fireEvent.pointerDown(within(grip).getByRole('button', { name: 'Minimize' }), { button: 0, clientX: 600, clientY: 400, pointerId: 1 })
    fireEvent.pointerMove(grip, { clientX: 100, clientY: 100, pointerId: 1 })
    expect(document.querySelector('.tw-ghost')).toBeNull()
    fireEvent.pointerDown(grip, { button: 0, clientX: 600, clientY: 400, pointerId: 1 })
    fireEvent.pointerMove(grip, { clientX: -9000, clientY: 9000, pointerId: 1 })
    fireEvent.pointerUp(grip, { clientX: -9000, clientY: 9000, pointerId: 1 })
    expect(kept().position).toEqual({ right: window.innerWidth - 340, bottom: 16 })
  })

  it('is moved by holding the other party’s name too, which a press alone still opens the choice from', async () => {
    keep(OPEN_LEAD)
    renderApp({ path: '/desk', node: nodeWith(), enrolled: true })
    const name = await within(await frame()).findByRole('button', { name: 'Lead Team App' })
    fireEvent.pointerDown(name, { button: 0, clientX: 600, clientY: 400, pointerId: 1 })
    fireEvent.pointerMove(name, { clientX: 560, clientY: 380, pointerId: 1 })
    fireEvent.pointerUp(name, { clientX: 560, clientY: 380, pointerId: 1 })
    fireEvent.click(name, { detail: 1 })
    expect(kept().position).toEqual({ right: 56, bottom: 36 })
    expect(screen.queryByRole('heading', { name: 'Choose a conversation' })).not.toBeInTheDocument()
    // A press that does not move is the name's.
    fireEvent.pointerDown(name, { button: 0, clientX: 560, clientY: 380, pointerId: 1 })
    fireEvent.pointerMove(name, { clientX: 561, clientY: 381, pointerId: 1 })
    fireEvent.pointerUp(name, { clientX: 561, clientY: 381, pointerId: 1 })
    fireEvent.click(name, { detail: 1 })
    expect(await screen.findByRole('heading', { name: 'Choose a conversation' })).toBeInTheDocument()
    expect(kept().position).toEqual({ right: 56, bottom: 36 })
  })

  it('docks when it is let go at the right edge of the screen, with the place it docks into shown while it is held there', async () => {
    keep(OPEN_LEAD)
    renderApp({ path: '/desk', node: nodeWith(), enrolled: true })
    const grip = await head()
    fireEvent.pointerDown(grip, { button: 0, clientX: 700, clientY: 400, pointerId: 1 })
    fireEvent.pointerMove(grip, { clientX: 800, clientY: 400, pointerId: 1 })
    expect(document.querySelector('.tw-dock-target')).toBeNull()
    fireEvent.pointerMove(grip, { clientX: window.innerWidth - 4, clientY: 400, pointerId: 1 })
    expect(document.querySelector('.tw-dock-target')).not.toBeNull()
    fireEvent.pointerUp(grip, { clientX: window.innerWidth - 4, clientY: 400, pointerId: 1 })
    expect(document.querySelector('.tw-dock-target')).toBeNull()
    expect(await frame()).toHaveClass('is-docked')
    expect(kept()).toMatchObject({ layout: 'docked', position: null })
    expect(document.documentElement).toHaveAttribute('data-talk-docked')
  })

  it('floats again when a docked window’s head is taken away from the side, where it is let go', async () => {
    keep({ ...OPEN_LEAD, layout: 'docked' })
    renderApp({ path: '/desk', node: nodeWith(), enrolled: true })
    const grip = await head()
    expect(grip).toHaveClass('is-grip')
    fireEvent.pointerDown(grip, { button: 0, clientX: window.innerWidth - 100, clientY: 20, pointerId: 1 })
    fireEvent.pointerMove(grip, { clientX: window.innerWidth - 400, clientY: 220, pointerId: 1 })
    // Held, it is drawn floating; the page keeps the room until it is let go.
    expect(await frame()).toHaveClass('is-floating')
    fireEvent.pointerUp(grip, { clientX: window.innerWidth - 400, clientY: 220, pointerId: 1 })
    expect(await frame()).toHaveClass('is-floating')
    expect(kept().layout).toBe('floating')
    expect(kept().position).not.toBeNull()
    expect(document.documentElement).not.toHaveAttribute('data-talk-docked')
  })

  it('stays docked when its head is pressed and let go at the side', async () => {
    keep({ ...OPEN_LEAD, layout: 'docked' })
    renderApp({ path: '/desk', node: nodeWith(), enrolled: true })
    const grip = await head()
    fireEvent.pointerDown(grip, { button: 0, clientX: window.innerWidth - 100, clientY: 20, pointerId: 1 })
    fireEvent.pointerUp(grip, { clientX: window.innerWidth - 100, clientY: 20, pointerId: 1 })
    expect(await frame()).toHaveClass('is-docked')
    expect(kept().layout).toBe('docked')
  })
})

describe('making the window bigger or smaller', () => {
  const handle = async (name: string): Promise<HTMLElement> => (await frame()).querySelector(`.tw-resize-${name}`) as HTMLElement

  it('follows the pointer by an edge or a corner, and keeps the size it was let go at, over a page change too', async () => {
    keep(OPEN_LEAD)
    const { history } = renderApp({ path: '/desk', node: nodeWith(), enrolled: true })
    const corner = await handle('nw')
    fireEvent.pointerDown(corner, { button: 0, clientX: 600, clientY: 300, pointerId: 1 })
    fireEvent.pointerMove(corner, { clientX: 520, clientY: 250, pointerId: 1 })
    expect(await frame()).toHaveStyle({ width: '420px', height: '480px', right: '16px', bottom: '16px' })
    fireEvent.pointerUp(corner, { clientX: 520, clientY: 250, pointerId: 1 })
    expect(kept().size).toEqual({ width: 420, height: 480 })
    await act(async () => history.push('/settings'))
    await screen.findByRole('heading', { level: 1, name: 'Settings' })
    expect(await frame()).toHaveStyle({ width: '420px', height: '480px' })
  })

  it('cannot be made smaller than the least or bigger than the most it can be', async () => {
    keep(OPEN_LEAD)
    renderApp({ path: '/desk', node: nodeWith(), enrolled: true })
    const side = await handle('w')
    fireEvent.pointerDown(side, { button: 0, clientX: 600, clientY: 300, pointerId: 1 })
    fireEvent.pointerUp(side, { clientX: 2000, clientY: 300, pointerId: 1 })
    expect(kept().size?.width).toBe(280)
    fireEvent.pointerDown(side, { button: 0, clientX: 600, clientY: 300, pointerId: 1 })
    fireEvent.pointerUp(side, { clientX: -4000, clientY: 300, pointerId: 1 })
    expect(kept().size?.width).toBe(Math.min(720, window.innerWidth - 16))
  })

  it('is made bigger or smaller with the arrow keys on its left side and its top, which say the width and the height', async () => {
    const user = userEvent.setup()
    keep(OPEN_LEAD)
    renderApp({ path: '/desk', node: nodeWith(), enrolled: true })
    const window = await frame()
    const [height, width] = within(window).getAllByRole('separator', { name: 'Talk' }) as [HTMLElement, HTMLElement]
    expect(width).toHaveAttribute('aria-orientation', 'vertical')
    expect(width).toHaveAttribute('aria-valuenow', '340')
    expect(height).toHaveAttribute('aria-orientation', 'horizontal')
    expect(height).toHaveAttribute('aria-valuenow', '430')
    width.focus()
    await user.keyboard('{ArrowLeft}{ArrowLeft}')
    expect(kept().size).toEqual({ width: 372, height: 430 })
    expect(width).toHaveAttribute('aria-valuenow', '372')
    await user.keyboard('{ArrowRight}{ArrowUp}')
    expect(kept().size).toEqual({ width: 356, height: 430 })
    height.focus()
    await user.keyboard('{ArrowUp}')
    expect(kept().size).toEqual({ width: 356, height: 446 })
    await user.keyboard('{ArrowDown}{ArrowDown}')
    expect(kept().size).toEqual({ width: 356, height: 414 })
  })

  it('has no edges to hold while it is docked or minimized', async () => {
    const user = userEvent.setup()
    keep(OPEN_LEAD)
    renderApp({ path: '/desk', node: nodeWith(), enrolled: true })
    const window = await frame()
    expect(window.querySelectorAll('.tw-resize')).toHaveLength(8)
    await user.click(within(window).getByRole('button', { name: 'Minimize' }))
    expect(window.querySelector('.tw-resize')).toBeNull()
    await user.click(within(window).getByRole('button', { name: 'Expand' }))
    await user.click(within(window).getByRole('button', { name: 'Dock to the side' }))
    expect(window.querySelector('.tw-resize')).toBeNull()
  })
})

describe('the bar of the inbox’s sign buttons', () => {
  const watchers: Array<{ callback: IntersectionObserverCallback; target: Element | undefined }> = []

  function stubIntersectionObserver(): void {
    watchers.length = 0
    class Stub {
      private readonly watcher: (typeof watchers)[number]
      constructor(callback: IntersectionObserverCallback) {
        this.watcher = { callback, target: undefined }
        watchers.push(this.watcher)
      }
      observe(target: Element): void {
        this.watcher.target = target
      }
      disconnect(): void {}
      unobserve(): void {}
      takeRecords(): IntersectionObserverEntry[] {
        return []
      }
    }
    Object.defineProperty(window, 'IntersectionObserver', { value: Stub, configurable: true })
  }

  const setBoxInView = (isInView: boolean): void => {
    for (const { callback, target } of watchers) if (target?.classList.contains('inbox-act')) act(() => callback([{ isIntersecting: isInView, intersectionRatio: isInView ? 1 : 0, target } as IntersectionObserverEntry], {} as IntersectionObserver))
  }

  /** A bar is as high as the layout makes it, which a test has no layout for: it is 56 px. */
  const barIs56 = (): void => {
    const real = HTMLElement.prototype.getBoundingClientRect
    vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
      return this.classList.contains('inbox-bar') ? ({ height: 56, width: 400, top: 0, left: 0, right: 400, bottom: 56, x: 0, y: 0, toJSON: () => ({}) } as DOMRect) : real.call(this)
    })
  }

  it('is kept above while it is drawn, and the window goes back to where it was moved to when the bar goes', async () => {
    stubIntersectionObserver()
    barIs56()
    keep(OPEN_LEAD)
    renderApp({ path: PROPOSAL_OPEN, node: nodeWith(), enrolled: true })
    await screen.findByRole('heading', { level: 2, name: 'Add a second frontend agent' })
    const window = await frame()
    expect(window.style.bottom).toBe('16px')
    setBoxInView(false)
    await screen.findByRole('group', { name: 'Decide or comment' })
    await waitFor(() => expect(window.style.bottom).toBe('68px'))
    setBoxInView(true)
    await waitFor(() => expect(window.style.bottom).toBe('16px'))
  })

  it('cannot be moved onto the bar, and the window is no taller than the room above it', async () => {
    stubIntersectionObserver()
    barIs56()
    keep(OPEN_LEAD)
    renderApp({ path: PROPOSAL_OPEN, node: nodeWith(), enrolled: true })
    await screen.findByRole('heading', { level: 2, name: 'Add a second frontend agent' })
    setBoxInView(false)
    await screen.findByRole('group', { name: 'Decide or comment' })
    const grip = (await frame()).querySelector('.tw-head') as HTMLElement
    fireEvent.pointerDown(grip, { button: 0, clientX: 600, clientY: 400, pointerId: 1 })
    fireEvent.pointerMove(grip, { clientX: 600, clientY: 9000, pointerId: 1 })
    expect((await frame()).style.bottom).toBe('68px')
    fireEvent.pointerUp(grip, { clientX: 600, clientY: 9000, pointerId: 1 })
    expect((await frame()).style.bottom).toBe('68px')
  })

  it('is kept above by the tab too', async () => {
    stubIntersectionObserver()
    barIs56()
    keep({ ...OPEN_LEAD, presence: 'closed' })
    renderApp({ path: PROPOSAL_OPEN, node: nodeWith(), enrolled: true })
    await screen.findByRole('heading', { level: 2, name: 'Add a second frontend agent' })
    const pill = await tab()
    expect(pill.style.bottom).toBe('calc(var(--tabbar-h) + 16px)')
    setBoxInView(false)
    await screen.findByRole('group', { name: 'Decide or comment' })
    await waitFor(() => expect(pill.style.bottom).toBe('calc(var(--tabbar-h) + 68px)'))
  })
})

describe('on a phone', () => {
  const PHONE = '(max-width: 719px)'

  it('is a head above the bars when minimized, and opens as a sheet from below with a veil that minimizes it, and no button to dock', async () => {
    stubMatchMedia([PHONE])
    const user = userEvent.setup()
    keep({ ...OPEN_LEAD, layout: 'docked', presence: 'minimized' })
    renderApp({ path: '/desk', node: nodeWith(), enrolled: true })
    const minimizedSheet = await screen.findByRole('region', { name: 'Talk' })
    expect(minimizedSheet).toHaveClass('is-minimized')
    expect(document.querySelector('.tw-scrim')).toBeNull()
    await user.click(within(minimizedSheet).getByRole('button', { name: 'Lead Team App' }))
    const sheet = await screen.findByRole('dialog', { name: 'Talk' })
    expect(sheet).toHaveAttribute('aria-modal', 'true')
    expect(await within(sheet).findByRole('textbox', { name: 'Message to Lead' })).toBeInTheDocument()
    expect(within(sheet).queryByRole('button', { name: /Dock to the side|Float/ })).not.toBeInTheDocument()
    expect(document.documentElement).not.toHaveAttribute('data-talk-docked')
    // The layout that was kept is not changed by looking at the phone.
    expect(kept().layout).toBe('docked')
    fireEvent.click(document.querySelector('.tw-scrim') as HTMLElement)
    expect(await screen.findByRole('region', { name: 'Talk' })).toHaveClass('is-minimized')
    expect(screen.queryByRole('dialog', { name: 'Talk' })).not.toBeInTheDocument()
    expect(document.querySelector('.tw-pill')).toBeNull()
  })

  it('chooses a conversation in the sheet as in the window', async () => {
    stubMatchMedia([PHONE])
    const user = userEvent.setup()
    keep(OPEN_LEAD)
    renderApp({ path: '/desk', node: nodeWith(), enrolled: true })
    const sheet = await screen.findByRole('dialog', { name: 'Talk' })
    await user.click(await within(sheet).findByRole('button', { name: 'Lead Team App' }))
    await user.click(await within(sheet).findByRole('button', { name: 'Open the conversation with SWE 1' }))
    expect(await within(sheet).findByRole('button', { name: 'SWE 1 Team App' })).toBeInTheDocument()
    expect(kept().place).toEqual({ org: 'acme', team: 'app', talkWith: 'swe-1' })
  })

  it('closes with Escape', async () => {
    stubMatchMedia([PHONE])
    const user = userEvent.setup()
    keep(OPEN_LEAD)
    renderApp({ path: '/desk', node: nodeWith(), enrolled: true })
    await screen.findByRole('dialog', { name: 'Talk' })
    await user.keyboard('{Escape}')
    await waitFor(() => expect(screen.queryByRole('dialog', { name: 'Talk' })).not.toBeInTheDocument())
    expect(kept().presence).toBe('closed')
  })
})

describe('its words', () => {
  it('say what the table of words agreed, in Japanese', async () => {
    const user = userEvent.setup()
    keep(OPEN_LEAD)
    renderApp({ path: '/desk', node: nodeWith(), enrolled: true, locale: 'ja' })
    const window = await screen.findByRole('complementary', { name: 'チャット' })
    for (const name of ['横に固定', '小さくする', '閉じる']) expect(await within(window).findByRole('button', { name })).toBeInTheDocument()
    await user.click(within(window).getByRole('button', { name: '横に固定' }))
    expect(within(window).getByRole('button', { name: '浮かせる' })).toBeInTheDocument()
    await user.click(within(window).getByRole('button', { name: /^Lead チーム/ }))
    expect(within(window).getByRole('heading', { name: 'チャットを選ぶ' })).toBeInTheDocument()
    await user.click(within(window).getByRole('button', { name: '閉じる' }))
    expect(await screen.findByRole('button', { name: 'チャット' })).toBeInTheDocument()
  })
})
