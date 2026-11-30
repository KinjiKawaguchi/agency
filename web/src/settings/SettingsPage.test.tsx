import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { renderApp } from '../test/render'
import { createApiClient } from '../api/client'
import { createMockNode } from '../mock/node'
import { heldNode } from '../test/heldNode'
import { createTestNode } from '../test/testDevice'

const PHONE = '(max-width: 719px)'

/** A browser whose window is as wide as the queries asked for say. */
function stubMatchMedia(matching: readonly string[]): void {
  Object.defineProperty(window, 'matchMedia', {
    value: (query: string) => ({ matches: matching.includes(query), media: query, addEventListener: () => undefined, removeEventListener: () => undefined }),
    configurable: true,
  })
}

afterEach(() => {
  Reflect.deleteProperty(window, 'matchMedia')
  window.localStorage.clear()
})

describe('the settings screen', () => {
  it('lists the rows in four groups, and opens the first one beside the list on a wide screen', async () => {
    renderApp({ path: '/settings', enrolled: true })
    await screen.findByRole('heading', { level: 1, name: 'Settings' })
    const list = within(await screen.findByRole('region', { name: 'Settings' }))
    expect(list.getAllByRole('heading', { level: 2 }).map((heading) => heading.textContent)).toEqual(['Security', 'Connections', 'Notifications', 'Display'])
    expect(await screen.findByRole('button', { name: /^Browsers and apps that sign/ })).toHaveAttribute('aria-current', 'true')
    expect(screen.queryByRole('button', { name: /^Settings/ })).not.toBeInTheDocument()
  })

  it('shows the list alone on a phone, opens a row as a screen of its own, and goes back to the list', async () => {
    stubMatchMedia([PHONE])
    const user = userEvent.setup()
    renderApp({ path: '/settings', enrolled: true })
    const first = await screen.findByRole('button', { name: /^Confirm before deciding/ })
    expect(screen.queryByRole('article')).not.toBeInTheDocument()
    await user.click(first)
    expect(await screen.findByRole('heading', { level: 2, name: 'Confirm before deciding' })).toBeInTheDocument()
    expect(screen.getByRole('switch')).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: /Settings/ }))
    expect(await screen.findByRole('heading', { level: 2, name: 'Security' })).toBeInTheDocument()
    expect(screen.queryByRole('switch')).not.toBeInTheDocument()
  })

  it('keeps the viewer’s icon the current page while a row is open', async () => {
    renderApp({ path: '/settings?item=confirm', enrolled: true })
    expect(await screen.findByRole('link', { name: 'Settings' })).toHaveAttribute('aria-current', 'page')
  })

  it('keeps the open row in the address, so that a link opens the same row', async () => {
    const user = userEvent.setup()
    const { history } = renderApp({ path: '/settings', enrolled: true })
    await user.click(await screen.findByRole('button', { name: /^Home node/ }))
    expect(await screen.findByRole('heading', { level: 2, name: 'Home node' })).toBeInTheDocument()
    expect(history.location.search).toContain('item=node')
  })

  it('says the confirmation’s value in its row, and the row changes when the switch does', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/settings?item=confirm', enrolled: true, confirmBefore: true })
    const row = await screen.findByRole('button', { name: /^Confirm before deciding/ })
    expect(row).not.toHaveTextContent('Do not ask')
    await user.click(await screen.findByRole('switch'))
    expect(row).toHaveTextContent('Do not ask')
  })

  it('has no row of the owner’s for a member the node hosts, and does not open one by its address', async () => {
    renderApp({ path: '/settings?item=node', node: createTestNode({ guest: { member: 'carol', label: 'Carol' } }), enrolled: true })
    await screen.findByRole('button', { name: /^Browsers and apps that sign/ })
    expect(screen.queryByRole('button', { name: /^Home node/ })).not.toBeInTheDocument()
    expect(screen.queryByRole('region', { name: 'Home nodes' })).not.toBeInTheDocument()
  })

  it('opens the colors and language row, and changes the language', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/settings?item=look', enrolled: true })
    const language = within(await screen.findByRole('group', { name: 'Language' }))
    await user.click(language.getByRole('button', { name: '日本語' }))
    expect(await screen.findByRole('heading', { level: 1, name: '設定' })).toBeInTheDocument()
  })

  it('leads the old address of the devices to the row of the browsers and apps', async () => {
    const { history } = renderApp({ path: '/devices', enrolled: true })
    await screen.findByRole('heading', { level: 2, name: 'Browsers and apps that sign' })
    expect(history.location.pathname).toBe('/settings')
    expect(history.location.search).toContain('item=browsers')
  })
})

describe('the rows of the connections', () => {
  it('says what the node gave of itself: its address, its version and that it answers, and lists the other home nodes under them', async () => {
    renderApp({ path: '/settings?item=node', enrolled: true })
    const detail = within(await screen.findByRole('article'))
    expect(await detail.findByText('0.4.0')).toBeInTheDocument()
    expect(detail.getByText(window.location.host)).toBeInTheDocument()
    expect(detail.getByText('Connected')).toBeInTheDocument()
    expect(detail.getByRole('region', { name: 'Home nodes' })).toBeInTheDocument()
  })

  it('says the node’s median in its row, as the bound the node gave, and opens the speeds', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/settings', node: createMockNode({ metrics: 'usual' }), enrolled: true })
    const row = await screen.findByRole('button', { name: /^Node response speed/ })
    await waitFor(() => expect(row).toHaveTextContent(/≤ \d/))
    await user.click(row)
    expect(await screen.findByRole('heading', { level: 2, name: 'Response time of this node' })).toBeInTheDocument()
  })

  it('leaves the speed row out for a viewer the node does not give the measurements to, without an alert', async () => {
    const node = createMockNode()
    const answers: number[] = []
    const client = createApiClient(async (request) => {
      const answer = await node.handle(request)
      if (new URL(request.url, 'http://mock.local').pathname === '/api/metrics') answers.push(answer.status)
      return answer
    })
    renderApp({ path: '/settings?item=speed', node, client, enrolled: true })
    await screen.findByRole('button', { name: /^Home node/ })
    await waitFor(() => expect(answers).toEqual([403]))
    await new Promise((resolve) => setTimeout(resolve, 50))
    expect(screen.queryByRole('button', { name: /^Node response speed/ })).not.toBeInTheDocument()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })

  it('lists the speed row only once the node has said the viewer has it, so that it never shows and goes', async () => {
    const node = createMockNode({ metrics: 'usual' })
    const { client, release } = heldNode(node, ['/api/metrics'])
    renderApp({ path: '/settings', node, client, enrolled: true })
    await screen.findByRole('button', { name: /^Home node/ })
    expect(screen.queryByRole('button', { name: /^Node response speed/ })).not.toBeInTheDocument()
    release()
    expect(await screen.findByRole('button', { name: /^Node response speed/ })).toBeInTheDocument()
  })

  it('does not ask a hosted member’s node for its measurements', async () => {
    const asked: string[] = []
    const node = createTestNode({ guest: { member: 'carol', label: 'Carol' } })
    const client = createApiClient(async (request) => {
      asked.push(new URL(request.url, 'http://mock.local').pathname)
      return node.handle(request)
    })
    renderApp({ path: '/settings', node, client, enrolled: true })
    await screen.findByRole('button', { name: /^Browsers and apps that sign/ })
    await new Promise((resolve) => setTimeout(resolve, 50))
    expect(asked).not.toContain('/api/metrics')
  })
})

/** Where the router is in its entries. */
const indexOf = (history: { location: { state: { __TSR_index: number } } }): number => history.location.state.__TSR_index

describe('the back gesture of a phone', () => {
  it('goes from a row to the list, and the button of the screen does the same without stacking the list twice', async () => {
    stubMatchMedia([PHONE])
    const user = userEvent.setup()
    const { history } = renderApp({ path: '/settings', enrolled: true })
    const before = history.length
    await user.click(await screen.findByRole('button', { name: /^Confirm before deciding/ }))
    expect(history.length).toBe(before + 1)
    expect(await screen.findByRole('switch')).toBeInTheDocument()
    act(() => history.back())
    expect(await screen.findByRole('heading', { level: 2, name: 'Security' })).toBeInTheDocument()
    await user.click(await screen.findByRole('button', { name: /^Home node/ }))
    await user.click(await screen.findByRole('button', { name: /Settings/ }))
    expect(await screen.findByRole('heading', { level: 2, name: 'Security' })).toBeInTheDocument()
    expect(history.location.search).toBe('')
    expect(indexOf(history)).toBe(before - 1)
  })

  it('closes a row that was opened by its address, which has nothing to go back to, in place', async () => {
    stubMatchMedia([PHONE])
    const user = userEvent.setup()
    const { history } = renderApp({ path: '/settings?item=confirm', enrolled: true })
    const index = indexOf(history)
    await user.click(await screen.findByRole('button', { name: /Settings/ }))
    expect(await screen.findByRole('heading', { level: 2, name: 'Security' })).toBeInTheDocument()
    expect(indexOf(history)).toBe(index)
  })

  it('opens a row beside the list on a wide screen in place, so that back leaves the settings', async () => {
    const user = userEvent.setup()
    const { history } = renderApp({ path: '/settings', enrolled: true })
    const before = history.length
    await user.click(await screen.findByRole('button', { name: /^Home node/ }))
    expect(history.length).toBe(before)
  })
})
