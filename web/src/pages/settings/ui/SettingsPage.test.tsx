import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { currentQueryClient, renderApp } from '@/test/render'
import { deviceChangeCalls } from '@/api/calls/deviceChanges'
import { createApiClient } from '@/api/client'
import { deviceKeyOf, generateKeyPair } from '@/entities/device-key'
import { createMockNode } from '@/mock/node'
import { heldNode } from '@/test/heldNode'
import { createTestNode } from '@/test/testDevice'

const PHONE = '(max-width: 719px)'
/** The way back over an open page, where it is a screen of its own. */
const back = () => screen.getByRole('button', { name: 'Settings' })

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

/** The list of the pages stands in the page where the main menu is folded. */
const foldMenu = () => window.localStorage.setItem('agency.menu', 'folded')
const PAGES = ['Display and input', 'Notifications', 'Browsers and apps that sign', 'Home node', 'Developer']

describe('the pages of the settings in the main menu', () => {
  it('stand under the entry in their order, with the first one open and no list beside it', async () => {
    renderApp({ path: '/settings', enrolled: true })
    await screen.findByRole('heading', { level: 1, name: 'Settings' })
    const rows = within(await screen.findByRole('list', { name: 'Settings' })).getAllByRole('link')
    expect(rows).toHaveLength(PAGES.length)
    rows.forEach((row, index) => expect(row).toHaveAccessibleName(PAGES[index]))
    expect(rows[0]).toHaveAttribute('aria-current', 'page')
    expect(screen.getByRole('heading', { level: 2, name: 'Display and input' })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /^Display and input/ })).not.toBeInTheDocument()
  })

  it('name the open page once: the entry above says only that it is in the settings', async () => {
    renderApp({ path: '/settings?item=node', enrolled: true })
    expect(await screen.findByRole('link', { name: 'Home node' })).toHaveAttribute('aria-current', 'page')
    // The entry gives the mark of the open page to its row once the rows are there.
    await waitFor(() => expect(screen.getByRole('link', { name: 'Settings' })).toHaveAttribute('aria-current', 'true'))
  })

  it('keep the open page in the address, so that a link opens the same page', async () => {
    const user = userEvent.setup()
    const { history } = renderApp({ path: '/settings', enrolled: true })
    await user.click(await screen.findByRole('link', { name: 'Home node' }))
    expect(await screen.findByRole('heading', { level: 2, name: 'Home node' })).toBeInTheDocument()
    expect(history.location.search).toContain('item=node')
  })

  it('leave out the owner’s for a member the node hosts, whom the address does not open it for', async () => {
    renderApp({ path: '/settings?item=node', node: createTestNode({ guest: { member: 'carol', label: 'Carol' } }), enrolled: true })
    expect(await screen.findByRole('link', { name: 'Display and input' })).toHaveAttribute('aria-current', 'page')
    expect(screen.queryByRole('link', { name: 'Home node' })).not.toBeInTheDocument()
    expect(screen.queryByRole('list', { name: 'Home nodes' })).not.toBeInTheDocument()
  })
})

describe('the browsers waiting to be approved', () => {
  const waiting = async () => {
    const node = createTestNode()
    const key = await deviceKeyOf(await generateKeyPair())
    await createApiClient((request) => node.handle(request)).calls(deviceChangeCalls).requestDevice({ label: 'Laptop', publicKey: key.publicKey })
    return node
  }

  it('are counted on their page’s row in the menu, as on the entry', async () => {
    renderApp({ path: '/settings', node: await waiting(), enrolled: true })
    const row = await screen.findByRole('link', { name: 'Browsers and apps that sign 1 waiting to be approved' })
    expect(row.querySelector('.page-row-mark')).toHaveTextContent('1')
    expect(document.querySelectorAll('.page-row-mark')).toHaveLength(1)
  })

  it('are counted on its row in the list', async () => {
    foldMenu()
    renderApp({ path: '/settings', node: await waiting(), enrolled: true })
    const row = await screen.findByRole('button', { name: /^Browsers and apps that sign 1 waiting to be approved/ })
    expect(row.querySelector('.page-row-mark')).toHaveTextContent('1')
  })

  it('are no number at all where none waits', async () => {
    foldMenu()
    renderApp({ path: '/settings', enrolled: true })
    await screen.findByRole('button', { name: /^Browsers and apps that sign/ })
    await waitFor(() => expect(currentQueryClient().isFetching()).toBe(0))
    expect(document.querySelector('.page-row-mark')).toBeNull()
  })
})

describe('the settings screen', () => {
  it('lists the pages beside the open one with the menu folded, with no value and no group', async () => {
    foldMenu()
    renderApp({ path: '/settings', enrolled: true })
    const list = within(await screen.findByRole('region', { name: 'Settings' }))
    const rows = await waitFor(() => {
      const found = list.getAllByRole('button')
      expect(found).toHaveLength(PAGES.length)
      return found
    })
    expect(rows.map((row) => row.textContent)).toEqual(PAGES.map((name) => `${name}›`))
    expect(rows[0]).toHaveAttribute('aria-current', 'true')
    expect(list.queryByRole('heading', { level: 2 })).not.toBeInTheDocument()
  })

  it('shows the list alone on a phone, opens a row as a screen of its own, and goes back to the list', async () => {
    stubMatchMedia([PHONE])
    const user = userEvent.setup()
    renderApp({ path: '/settings', enrolled: true })
    const first = await screen.findByRole('button', { name: /^Display and input/ })
    expect(screen.queryByRole('article')).not.toBeInTheDocument()
    await user.click(first)
    expect(await screen.findByRole('heading', { level: 2, name: 'Display and input' })).toBeInTheDocument()
    expect(screen.getByRole('group', { name: 'Theme' })).toBeInTheDocument()
    await user.click(back())
    await waitFor(() => expect(screen.queryByRole('article')).not.toBeInTheDocument())
    expect(screen.queryByRole('group', { name: 'Theme' })).not.toBeInTheDocument()
  })

  it('opens the list on a phone at the address the account had', async () => {
    stubMatchMedia([PHONE])
    renderApp({ path: '/settings?item=account', enrolled: true })
    expect(await screen.findByRole('button', { name: /^Display and input/ })).toBeInTheDocument()
    expect(screen.queryByRole('article')).not.toBeInTheDocument()
  })

  it('opens the page of display and input, and changes the language', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/settings?item=look', enrolled: true })
    const language = within(await screen.findByRole('group', { name: 'Language' }))
    await user.click(language.getByRole('button', { name: '日本語' }))
    expect(await screen.findByRole('heading', { level: 1, name: '設定' })).toBeInTheDocument()
  })

  it('changes the color from its page', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/settings?item=look', enrolled: true })
    await user.click(within(await screen.findByRole('group', { name: 'Theme' })).getByRole('button', { name: 'Dark' }))
    expect(document.documentElement.dataset.theme).toBe('dark')
  })

  it('leads the old address of the devices to the page of the browsers and apps', async () => {
    const { history } = renderApp({ path: '/devices', enrolled: true })
    await screen.findByRole('heading', { level: 2, name: 'Browsers and apps that sign' })
    expect(history.location.pathname).toBe('/settings')
    expect(history.location.search).toContain('item=browsers')
  })
})

describe('the pages of the node and of the developer', () => {
  it('says what the node gave of itself, its address and its version, in the list of the home nodes', async () => {
    renderApp({ path: '/settings?item=node', enrolled: true })
    const detail = within(await screen.findByRole('article'))
    expect(await detail.findByText('v0.4.0')).toBeInTheDocument()
    expect(detail.getByText(window.location.host)).toBeInTheDocument()
    expect(detail.getByRole('list', { name: 'Home nodes' })).toBeInTheDocument()
  })

  it('does not ask a hosted member’s node for its measurements', async () => {
    const asked: string[] = []
    const node = createTestNode({ guest: { member: 'carol', label: 'Carol' } })
    const client = createApiClient(async (request) => {
      asked.push(new URL(request.url, 'http://mock.local').pathname)
      return node.handle(request)
    })
    window.localStorage.setItem('agency.trials', 'on')
    renderApp({ path: '/settings?item=developer', node, client, enrolled: true })
    await screen.findByRole('switch', { name: 'Turn on developer features' })
    await new Promise((resolve) => setTimeout(resolve, 50))
    expect(asked).not.toContain('/api/metrics')
    window.localStorage.removeItem('agency.trials')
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
    await user.click(await screen.findByRole('button', { name: /^Display and input/ }))
    expect(history.length).toBe(before + 1)
    expect(await screen.findByRole('group', { name: 'Theme' })).toBeInTheDocument()
    act(() => history.back())
    await waitFor(() => expect(screen.queryByRole('article')).not.toBeInTheDocument())
    await user.click(await screen.findByRole('button', { name: /^Home node/ }))
    await user.click(await screen.findByRole('button', { name: /Settings/ }))
    await waitFor(() => expect(screen.queryByRole('article')).not.toBeInTheDocument())
    expect(history.location.search).toBe('')
    expect(indexOf(history)).toBe(before - 1)
  })

  it('closes a row that was opened by its address, which has nothing to go back to, in place', async () => {
    stubMatchMedia([PHONE])
    const user = userEvent.setup()
    const { history } = renderApp({ path: '/settings?item=look', enrolled: true })
    const index = indexOf(history)
    await user.click(await screen.findByRole('button', { name: /Settings/ }))
    await waitFor(() => expect(screen.queryByRole('article')).not.toBeInTheDocument())
    expect(indexOf(history)).toBe(index)
  })

  it('opens a row beside the list on a wide screen in place, so that back leaves the settings', async () => {
    foldMenu()
    const user = userEvent.setup()
    const { history } = renderApp({ path: '/settings', enrolled: true })
    const before = history.length
    await user.click(await screen.findByRole('button', { name: /^Home node/ }))
    expect(history.length).toBe(before)
  })
})

describe('a page whose reading is not there yet, or failed', () => {
  it('draws a bar for the list and keeps the words around it, then the list when the node answers', async () => {
    const node = createMockNode()
    const { client, release } = heldNode(node, ['/api/devices'])
    renderApp({ path: '/settings?item=browsers', node, client, enrolled: true })
    const article = await screen.findByRole('article')
    await waitFor(() => expect(within(article).getByRole('heading', { level: 3, name: 'Added devices' })).toBeInTheDocument())
    expect(article.querySelector('.skeleton')).not.toBeNull()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    release()
    await waitFor(() => expect(article.querySelector('.skeleton')).toBeNull())
  })

  it('says it could not be read, with the reason and a way to read it again', async () => {
    const user = userEvent.setup()
    const node = createMockNode()
    let isFailing = true
    const client = createApiClient(async (request) => {
      const path = new URL(request.url, 'http://mock.local').pathname
      if (isFailing && path === '/api/devices') return new Response(JSON.stringify({ error: 'The node is down.' }), { status: 503, headers: { 'content-type': 'application/json' } })
      return node.handle(request)
    })
    renderApp({ path: '/settings?item=browsers', node, client, enrolled: true })
    const alert = await screen.findByRole('alert', {}, { timeout: 4000 })
    expect(alert).toHaveTextContent('The node could not answer just now. Try again in a moment.')
    // The alert found first can be gone from the page by now (the page draws it again as its reads end), and a click on a button that is no longer on the page does nothing:
    // wait until no read is left, and click the alert that is there.
    await waitFor(() => expect(currentQueryClient().isFetching()).toBe(0))
    isFailing = false
    await user.click(within(await screen.findByRole('alert')).getByRole('button', { name: 'Load again' }))
    expect(await screen.findByLabelText('Pairing code of this device')).toBeInTheDocument()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })
})
