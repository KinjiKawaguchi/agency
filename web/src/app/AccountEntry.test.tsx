import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '../api/client'
import { phoneWidth } from '../test/phoneWidth'
import { renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'
import { warmInbox } from '../test/warmPages'

beforeAll(() => warmInbox())

const person = () => screen.findByRole('button', { name: 'Alice' })
const open = async (): Promise<HTMLElement> => {
  await userEvent.click(await person())
  return screen.findByRole('dialog', { name: 'Alice' })
}

/** The node, with what it says in `funding` of the viewer changed by `change`. */
function withFunding(change: (funding: Array<Record<string, unknown>>) => unknown[]) {
  const node = createTestNode()
  const client = createApiClient(async (request) => {
    const answer = await node.handle(request)
    if (new URL(request.url, 'http://mock.local').pathname !== '/api/me') return answer
    const me = (await answer.json()) as { funding: Array<Record<string, unknown>> }
    return new Response(JSON.stringify({ ...me, funding: change(me.funding) }), { status: answer.status, headers: { 'content-type': 'application/json' } })
  })
  return { node, client }
}

describe('the menu that opens from the person’s name', () => {
  it('shows each subscription with its windows, weekly first, when one runs out and when each resets', async () => {
    renderApp({ path: '/desk', enrolled: true })
    const menu = within(await open())
    expect(menu.getByRole('heading', { name: 'Plan limits' })).toBeInTheDocument()
    const personal = menu.getByRole('heading', { name: 'Personal plan' }).parentElement as HTMLElement
    expect(within(personal).getAllByRole('img').map((meter) => meter.getAttribute('aria-label'))).toEqual(['1 week: 52% used', '5 hours: 74% used'])
    const [weekly, short] = within(personal).getAllByText(/^Resets /)
    expect(weekly).toHaveTextContent(/^Resets [A-Za-z]+ \d+,? (at )?\d+(?::\d{2})? [AP]M$/)
    expect(short).toHaveTextContent(/^Resets \d+(?::\d{2})? [AP]M$/)
    expect(within(personal).getByText(/^Runs out around /)).toHaveTextContent(/^Runs out around \d+ [AP]M$/)
    expect(within(personal).getByText(/^Runs out around /).closest('.account-window')).toHaveTextContent('5 hours')
    const lab = menu.getByRole('heading', { name: 'Lab plan' }).parentElement as HTMLElement
    expect(within(lab).getAllByRole('img')).toHaveLength(1)
    expect(within(lab).queryByText(/^Runs out/)).not.toBeInTheDocument()
  })

  it('shows the actual minute of a plan reset that falls between hours', async () => {
    const reset = new Date(Date.now() + 3_600_000)
    reset.setMinutes(45, 0, 0)
    const plans = withFunding(([first]) => [
      { ...first, windows: [{ name: 'fiveHour', lengthHours: 5, utilization: 74, resetsAt: reset.toISOString() }] },
    ])
    renderApp({ path: '/desk', enrolled: true, ...plans })
    const time = await within(await open()).findByText(/^Resets /)
    expect(time).toHaveAttribute('datetime', reset.toISOString())
    expect(time).toHaveTextContent(/^Resets \d+:45 [AP]M$/)
  })

  it('has the way out where the node says it is, and none where the node says there is none', async () => {
    const { unmount } = renderApp({ path: '/desk', enrolled: true })
    expect(within(await open()).getByRole('link', { name: 'Sign out' })).toHaveAttribute('href', '/cdn-cgi/access/logout')
    unmount()
    const node = createTestNode()
    const client = createApiClient(async (request) => {
      const answer = await node.handle(request)
      if (new URL(request.url, 'http://mock.local').pathname !== '/api/about') return answer
      const { signOut: _, ...about } = (await answer.json()) as { signOut?: string; capabilities: string[] }
      return new Response(JSON.stringify({ ...about, capabilities: [...new Set([...about.capabilities, 'signOut'])] }), { headers: { 'content-type': 'application/json' } })
    })
    renderApp({ path: '/desk', node, client, enrolled: true })
    const menu = within(await open())
    expect(await menu.findByRole('heading', { name: 'Personal plan' })).toBeInTheDocument()
    await waitFor(() => expect(document.querySelector('[data-slot=popover] .skeleton')).toBeNull())
    expect(menu.queryByRole('link', { name: 'Sign out' })).not.toBeInTheDocument()
  })

  it('opens at the first press, which loads it, and leaves every later press to the browser', async () => {
    const show = vi.spyOn(HTMLElement.prototype, 'showPopover')
    renderApp({ path: '/desk', enrolled: true })
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    const menu = await open()
    expect(await person()).toHaveAttribute('popovertarget', menu.id)
    expect(menu).toHaveAttribute('popover', 'auto')
    expect(show).toHaveBeenCalledOnce()
    await userEvent.click(await person())
    expect(show).toHaveBeenCalledOnce()
    show.mockRestore()
  })

  it('keeps all but the first subscriptions behind a press, and says how many those are', async () => {
    renderApp({ path: '/desk', enrolled: true, ...withFunding(([first]) => ['One', 'Two', 'Three', 'Four'].map((label, at) => ({ ...first, id: label, label, windows: [{ name: 'sevenDay', lengthHours: 168, utilization: 40 - at, resetsAt: new Date(Date.now() + 86_400_000).toISOString() }] }))) })
    const menu = within(await open())
    expect(menu.getAllByRole('heading', { level: 3 }).map((one) => one.textContent)).toEqual(['One', 'Two'])
    await userEvent.click(menu.getByRole('button', { name: '2 more' }))
    expect(menu.getAllByRole('heading', { level: 3 }).map((one) => one.textContent)).toEqual(['One', 'Two', 'Three', 'Four'])
    await userEvent.click(menu.getByRole('button', { name: 'Fold' }))
    expect(menu.getAllByRole('heading', { level: 3 })).toHaveLength(2)
  })

  it('says nothing of limits to a viewer the node gives no subscription', async () => {
    renderApp({ path: '/desk', ...withFunding(() => []), enrolled: true })
    const menu = within(await open())
    expect(await menu.findByRole('link', { name: 'Sign out' })).toBeInTheDocument()
    expect(menu.queryByRole('heading')).not.toBeInTheDocument()
  })

  it('draws no number of a window whose reset has passed, and says that a subscription without windows could not be read', async () => {
    const past = new Date(Date.now() - 60_000).toISOString()
    renderApp({ path: '/desk', enrolled: true, ...withFunding(([first, second]) => [{ ...first, windows: [{ name: 'fiveHour', lengthHours: 5, utilization: 74, resetsAt: past }] }, { ...second, windows: [] }]) })
    const menu = within(await open())
    expect(menu.queryByRole('img')).not.toBeInTheDocument()
    expect(menu.queryByText(/74%/)).not.toBeInTheDocument()
    expect(menu.getByText('5 hours: no usage has been read since the reset.')).toBeInTheDocument()
    expect(menu.getByText('The usage of this plan could not be read.')).toBeInTheDocument()
  })

  it('is drawn anew at each opening: a number from before a reset that has passed since is gone', async () => {
    const resetsAt = Date.now() + 3_600_000
    renderApp({ path: '/desk', enrolled: true, ...withFunding(([first]) => [{ ...first, windows: [{ name: 'fiveHour', lengthHours: 5, utilization: 74, resetsAt: new Date(resetsAt).toISOString() }] }]) })
    const menu = await open()
    expect(within(menu).getByText('74%')).toBeInTheDocument()
    const now = vi.spyOn(Date, 'now').mockReturnValue(resetsAt + 1)
    // The tests' page has no opening of its own to tell of.
    act(() => void fireEvent(menu, Object.assign(new Event('beforetoggle'), { newState: 'open' })))
    expect(within(menu).queryByText('74%')).not.toBeInTheDocument()
    expect(within(menu).getByText('5 hours: no usage has been read since the reset.')).toBeInTheDocument()
    now.mockRestore()
  })
})

describe('the way out the node names', () => {
  it.each([
    ['a path of the host', '/cdn-cgi/access/logout'],
    ['an address of a gateway', 'https://login.example.com/logout?next=%2F'],
  ])('is the link where the node says it is: %s', async (_name, place) => {
    renderApp({ path: '/desk', node: createTestNode({ signOut: place }), enrolled: true })
    expect(await within(await open()).findByRole('link', { name: 'Sign out' })).toHaveAttribute('href', place)
  })

  it('keeps the path of Access when the node refuses to tell the page', async () => {
    const node = createTestNode({ signOut: 'https://login.example.com/logout' })
    const client = createApiClient(async (request) => (new URL(request.url, 'http://mock.local').pathname === '/api/about' ? new Response(JSON.stringify({ error: 'Not for this person.' }), { status: 403, headers: { 'content-type': 'application/json' } }) : node.handle(request)))
    renderApp({ path: '/desk', node, client, enrolled: true })
    expect(await within(await open()).findByRole('link', { name: 'Sign out' })).toHaveAttribute('href', '/cdn-cgi/access/logout')
  })
})

describe('the person’s face on a phone', () => {
  let restore: () => void
  beforeEach(() => {
    restore = phoneWidth()
  })
  afterEach(() => restore())

  it('stands at the head of the settings’ list and opens the same menu, with the limits and the way out', async () => {
    renderApp({ path: '/settings', enrolled: true })
    const list = within(await screen.findByRole('region', { name: 'Settings' }))
    const face = await list.findByRole('button', { name: 'Alice' })
    expect(face.querySelector('.face')).not.toBeNull()
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    const menu = within(await open())
    expect(menu.getByRole('heading', { name: 'Plan limits' })).toBeInTheDocument()
    expect(await menu.findByRole('link', { name: 'Sign out' })).toHaveAttribute('href', '/cdn-cgi/access/logout')
  })

  it('is not on the other entries', async () => {
    renderApp({ path: '/desk', enrolled: true })
    await screen.findByRole('link', { name: /^Settings/ })
    expect(screen.queryByRole('button', { name: 'Alice' })).not.toBeInTheDocument()
  })

  it('says that the limits could not be read, and reads them again at a press', async () => {
    const node = createTestNode()
    let isDown = true
    const client = createApiClient(async (request) => (isDown && new URL(request.url, 'http://mock.local').pathname === '/api/me' ? new Response(JSON.stringify({ error: 'The node is unavailable.' }), { status: 400, headers: { 'content-type': 'application/json' } }) : node.handle(request)))
    renderApp({ path: '/settings', node, client, enrolled: true })
    await userEvent.click(await screen.findByRole('button', { name: 'Account' }))
    const failed = await within(await screen.findByRole('dialog', { name: 'Account' })).findByRole('alert')
    isDown = false
    await userEvent.click(within(failed).getByRole('button', { name: 'Load again' }))
    const menu = within(await screen.findByRole('dialog', { name: 'Alice' }))
    expect(await menu.findByRole('heading', { name: 'Personal plan' })).toBeInTheDocument()
    expect(menu.queryByRole('alert')).not.toBeInTheDocument()
  })

  it('keeps the open menu and sign-out link while limits are read again', async () => {
    const node = createTestNode({ signOut: '/sign-out' })
    let release: () => void = () => undefined
    const reply = new Promise<void>((resolve) => (release = resolve))
    let isDown = true
    const client = createApiClient(async (request) => {
      if (new URL(request.url, 'http://mock.local').pathname === '/api/me') {
        if (isDown) return new Response(null, { status: 422 })
        await reply
      }
      return node.handle(request)
    })
    renderApp({ path: '/settings', node, client, enrolled: true })
    const trigger = await screen.findByRole('button', { name: 'Account' })
    await userEvent.click(trigger)
    const menu = await screen.findByRole('dialog', { name: 'Account' })
    isDown = false
    try {
      await userEvent.click(within(menu).getByRole('button', { name: 'Load again' }))
      expect(screen.getByRole('dialog', { name: 'Account' })).toBe(menu)
      expect(screen.getByRole('button', { name: 'Account' })).toBe(trigger)
      expect(menu.querySelectorAll('.account-waiting .skeleton')).toHaveLength(3)
      expect(within(menu).getByRole('link', { name: 'Sign out' })).toHaveAttribute('href', '/sign-out')
    } finally {
      release()
    }
    expect(await screen.findByRole('dialog', { name: 'Alice' })).toBe(menu)
  })

  it('keeps the way out where the viewer could not be read, under a name that is not theirs and with no face', async () => {
    const node = createTestNode()
    const client = createApiClient(async (request) => (new URL(request.url, 'http://mock.local').pathname === '/api/me' ? new Response(JSON.stringify({ error: 'The node is unavailable.' }), { status: 400, headers: { 'content-type': 'application/json' } }) : node.handle(request)))
    renderApp({ path: '/settings', node, client, enrolled: true })
    const account = await screen.findByRole('button', { name: 'Account' })
    expect(account.querySelector('.face')).toBeNull()
    await userEvent.click(account)
    const menu = within(await screen.findByRole('dialog', { name: 'Account' }))
    expect(await menu.findByRole('link', { name: 'Sign out' })).toHaveAttribute('href', '/cdn-cgi/access/logout')
  })
})
