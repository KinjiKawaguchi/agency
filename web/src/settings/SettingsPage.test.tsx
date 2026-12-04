import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { currentQueryClient, renderApp } from '../test/render'
import { createApiClient } from '../api/client'
import { createMockNode } from '../mock/node'
import { heldNode } from '../test/heldNode'
import { createTestNode } from '../test/testDevice'

const PHONE = '(max-width: 719px)'
const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })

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

describe('the account row of the settings', () => {
  const accountRow = () => screen.findByRole('button', { name: /^Account/ })

  it('stands alone at the top of the list with no heading, before the first group, named with the account’s name as the node gave it', async () => {
    renderApp({ path: '/settings', enrolled: true })
    const row = await accountRow()
    expect(row).toHaveAccessibleName('Account, Alice')
    expect(row.closest('.settings-account')).not.toBeNull()
    const list = within(await screen.findByRole('region', { name: 'Settings' }))
    expect(list.queryByRole('heading', { level: 2, name: 'Account' })).not.toBeInTheDocument()
    const groups = [...document.querySelectorAll('.settings-list > .settings-group')]
    expect(groups[0]).toContainElement(row)
    expect(groups[1]).toHaveTextContent('Security')
  })

  it('has the face as a decoration on its left, and the open mark at its end', async () => {
    renderApp({ path: '/settings', enrolled: true })
    const row = await accountRow()
    const face = row.querySelector('.settings-account-face') as HTMLElement
    expect(face).toHaveAttribute('aria-hidden', 'true')
    expect(face.querySelector('.face')).not.toBeNull()
    expect(row.firstElementChild).toBe(face)
    expect(row.lastElementChild?.textContent).toContain('›')
  })

  it('says it in Japanese as 「アカウント、名前」', async () => {
    renderApp({ path: '/settings', enrolled: true, locale: 'ja' })
    expect(await screen.findByRole('button', { name: /^アカウント/ })).toHaveAccessibleName('アカウント、Alice')
  })

  it('opens its own pane with the account’s name and one word button to sign out, and no other words', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/settings', enrolled: true })
    await user.click(await accountRow())
    const pane = within(await screen.findByRole('article'))
    expect(pane.getByRole('heading', { level: 2, name: 'Account' })).toBeInTheDocument()
    expect(pane.getByText('Alice')).toBeInTheDocument()
    // A node that does not list `signOut` cannot say: Access's path, as before.
    const signOut = await pane.findByRole('link', { name: 'Sign out' })
    expect(signOut).toHaveAttribute('href', '/cdn-cgi/access/logout')
    expect(pane.queryByRole('paragraph', { name: /./ })).not.toBeInTheDocument()
    expect(screen.getByRole('article').querySelector('header p')).toBeNull()
  })

  it('opens at its address, and leaves the first group’s row open beside the list otherwise', async () => {
    const first = renderApp({ path: '/settings?item=account', enrolled: true })
    expect(await screen.findByRole('heading', { level: 2, name: 'Account' })).toBeInTheDocument()
    expect(await accountRow()).toHaveAttribute('aria-current', 'true')
    first.unmount()
    renderApp({ path: '/settings', enrolled: true })
    expect(await screen.findByRole('button', { name: /^Browsers and apps that sign/ })).toHaveAttribute('aria-current', 'true')
  })

  it('shows no name, and no substitute word, when the account cannot be read', async () => {
    const node = createTestNode({})
    const client = createApiClient(async (request) => (new URL(request.url, 'http://mock.local').pathname === '/api/me' ? json({ error: 'The node is unavailable.' }, 400) : node.handle(request)))
    renderApp({ path: '/settings?item=account', node, client, enrolled: true })
    const row = await accountRow()
    await waitFor(() => expect(row).toHaveAccessibleName('Account'))
    expect(row.querySelector('.settings-value')?.textContent).toBe('›')
    expect(document.querySelector('.settings-account-name')).toBeNull()
    expect(await screen.findByRole('link', { name: 'Sign out' })).toBeInTheDocument()
  })

  describe('the sign-out the node names', () => {
    const open = async (options: Parameters<typeof createTestNode>[0]) => {
      renderApp({ path: '/settings?item=account', node: createTestNode(options), enrolled: true })
      await accountRow()
    }

    it.each([
      ['a path of the host', '/cdn-cgi/access/logout'],
      ['an address of a gateway', 'https://login.example.com/logout?next=%2F'],
    ])('draws the link where the node says it is: %s', async (_name, place) => {
      await open({ signOut: place })
      expect(await screen.findByRole('link', { name: 'Sign out' })).toHaveAttribute('href', place)
    })

    it('draws no link when the node lists the capability and has none, and the pane keeps the name', async () => {
      const node = createTestNode({ signOut: false })
      const seen: string[] = []
      const client = createApiClient(async (request) => {
        seen.push(new URL(request.url, 'http://mock.local').pathname)
        return node.handle(request)
      })
      renderApp({ path: '/settings?item=account', node, client, enrolled: true })
      expect(await within(await screen.findByRole('article')).findByText('Alice')).toBeInTheDocument()
      await waitFor(() => expect(seen).toContain('/api/about'))
      await act(async () => {})
      expect(screen.queryByText('Sign out')).not.toBeInTheDocument()
    })

    it('keeps the path of Access when the node refuses to tell the page', async () => {
      const node = createTestNode({ signOut: 'https://login.example.com/logout' })
      const client = createApiClient(async (request) => (new URL(request.url, 'http://mock.local').pathname === '/api/about' ? json({ error: 'Not for this person.' }, 403) : node.handle(request)))
      renderApp({ path: '/settings?item=account', node, client, enrolled: true })
      expect(await screen.findByRole('link', { name: 'Sign out' })).toHaveAttribute('href', '/cdn-cgi/access/logout')
    })
  })
})

describe('the settings screen', () => {
  it('lists the rows in four groups, and opens the first one beside the list on a wide screen', async () => {
    renderApp({ path: '/settings', enrolled: true })
    await screen.findByRole('heading', { level: 1, name: 'Settings' })
    const list = within(await screen.findByRole('region', { name: 'Settings' }))
    expect(list.getAllByRole('heading', { level: 2 }).map((heading) => heading.textContent)).toEqual(['Security', 'Connections', 'Notifications', 'Input', 'Display'])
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

  it('changes the color from the row, and says it in the list', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/settings?item=look', enrolled: true })
    await user.click(within(await screen.findByRole('group', { name: 'Theme' })).getByRole('button', { name: 'Dark' }))
    expect(document.documentElement.dataset.theme).toBe('dark')
    expect(screen.getByRole('button', { name: /^Colors and language/ })).toHaveTextContent('Dark · English')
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
    expect(await screen.findByRole('heading', { level: 2, name: 'Node response speed' })).toBeInTheDocument()
    // The row's heading and its line say what the section is: the section does not say its name again, and keeps only what a time means.
    expect(screen.queryByRole('heading', { name: 'Response time of this node' })).not.toBeInTheDocument()
    expect(screen.getByText('The speeds the node measured, and the speeds this screen measured.')).toBeInTheDocument()
    expect(screen.getByText(/the upper bound of the bucket the requests fell in/)).toBeInTheDocument()
    expect(screen.queryByText(/How long this node took to answer/)).not.toBeInTheDocument()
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

describe('a row whose reading is not there yet, or failed', () => {
  it('draws a bar for the list and keeps the words around it, then the list when the node answers', async () => {
    const node = createMockNode()
    const { client, release } = heldNode(node, ['/api/devices'])
    renderApp({ path: '/settings?item=browsers', node, client, enrolled: true })
    const row = await screen.findByRole('button', { name: /^Browsers and apps that sign/ })
    const article = within(await screen.findByRole('article'))
    expect(await article.findByRole('heading', { level: 2, name: 'Your devices' })).toBeInTheDocument()
    expect(row.querySelector('.skeleton')).not.toBeNull()
    expect(screen.queryByText('Could not be read.')).not.toBeInTheDocument()
    release()
    await waitFor(() => expect(row.querySelector('.skeleton')).toBeNull())
    expect(row).toHaveTextContent(/sign\d+›$/)
  })

  it('says it could not be read, with the reason and a way to read it again, in the row and in the open row', async () => {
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
    expect(alert).toHaveTextContent('Could not be read.')
    // The row's value is its own read of the same list, so it follows the block rather than coming with it.
    await waitFor(() => expect(screen.getByRole('button', { name: /^Browsers and apps that sign/ })).toHaveTextContent('Could not be read'), { timeout: 4000 })
    // The alert found first can be gone from the page by now (the page draws it again as its reads end), and a click on a button that is no longer on the page does nothing:
    // wait until no read is left, and click the alert that is there.
    await waitFor(() => expect(currentQueryClient().isFetching()).toBe(0))
    isFailing = false
    await user.click(within(await screen.findByRole('alert')).getByRole('button', { name: 'Read again' }))
    expect(await screen.findByLabelText('Pairing code of this device')).toBeInTheDocument()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })
})
