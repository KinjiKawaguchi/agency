import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { renderApp } from '../test/render'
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
