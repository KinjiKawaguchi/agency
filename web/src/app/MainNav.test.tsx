import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '../api/client'
import { deviceKeyOf, generateKeyPair } from '@/entities/device-key'
import { flakyNode } from '../test/flakyNode'
import { heldNode } from '../test/heldNode'
import { currentQueryClient, renderApp } from '../test/render'
import { createMockNode } from '../mock/node'
import { createTestNode, TEST_DEVICE, TEST_DEVICE_ID } from '../test/testDevice'
import { act } from '@testing-library/react'
import { deviceChangeCalls } from '../api/calls/deviceChanges'
import { NARROW } from './useMenuFold'
import { warmInbox } from '../test/warmPages'

beforeAll(() => warmInbox())

/** A browser whose window is as wide as the queries asked for say. */
function stubMatchMedia(matching: readonly string[]): void {
  Object.defineProperty(window, 'matchMedia', {
    value: (query: string) => ({ matches: matching.includes(query), media: query, addEventListener: () => undefined, removeEventListener: () => undefined }),
    configurable: true,
  })
}

afterEach(() => Reflect.deleteProperty(window, 'matchMedia'))

/** The entries themselves, without the rows of what waits under them. */
const entriesOf = (menu: HTMLElement): HTMLElement[] => within(menu).getAllByRole('link').filter((link) => link.closest('[data-slot=sidebar-menu-sub]') === null)
const labels = (menu: HTMLElement): (string | null)[] => entriesOf(menu).map((link) => link.textContent)

describe('the menus', () => {
  it('has four entries, in this order: the inbox, talk, the organization and settings', async () => {
    renderApp({ path: '/desk' })
    const main = await screen.findByRole('navigation', { name: 'Main menu' })
    expect(labels(main).map((text) => text?.replace(/\d+$/, ''))).toEqual(['Inbox', 'Talk', 'Organization', 'Settings'])
  })

  it('has a fifth for who asked for it in the developer’s settings: the latency', async () => {
    window.localStorage.setItem('agency.trials', 'on')
    window.localStorage.setItem('agency.latency', 'on')
    renderApp({ path: '/latency', node: createTestNode({ metrics: 'usual' }), enrolled: true })
    const main = await screen.findByRole('navigation', { name: 'Main menu' })
    expect(labels(main).map((text) => text?.replace(/\d+$/, ''))).toEqual(['Inbox', 'Talk', 'Organization', 'Settings', 'Latency'])
    expect(within(main).getByRole('link', { name: 'Latency' })).toHaveAttribute('aria-current', 'page')
    window.localStorage.removeItem('agency.trials')
    window.localStorage.removeItem('agency.latency')
  })

  it('says the name above the entries', async () => {
    renderApp({ path: '/desk' })
    await screen.findByRole('navigation', { name: 'Main menu' })
    expect(document.querySelector('[data-slot=sidebar-header]')).toHaveTextContent('Agency')
  })

  it('says beside the name the version the node gives of itself, and nothing until it has', async () => {
    const node = createTestNode()
    const { client, release } = heldNode(node, ['/api/about'])
    renderApp({ path: '/desk', node, client, enrolled: true })
    await screen.findByRole('link', { name: 'Organization' })
    const name = document.querySelector('.nav-name') as HTMLElement
    expect(name.textContent).toBe('Agency')
    release()
    await waitFor(() => expect(name.textContent).toBe('Agency v0.4.0'))
  })

  it('says no version to a member the node hosts, for whom it is not asked', async () => {
    const node = createTestNode({ guest: { member: 'carol', label: 'Carol' } })
    renderApp({ path: '/settings', node, enrolled: true })
    await screen.findByRole('link', { name: 'Display and input' })
    await waitFor(() => expect(currentQueryClient().isFetching()).toBe(0))
    expect(document.querySelector('.nav-name')?.textContent).toBe('Agency')
    expect(currentQueryClient().getQueryData(['about'])).toBeUndefined()
  })

  it('draws no Agency mark in the frame, wide or narrow', async () => {
    for (const matching of [[], ['(max-width: 719px)']]) {
      stubMatchMedia(matching)
      const { container, unmount } = renderApp({ path: '/desk' })
      await screen.findByRole('navigation', { name: 'Main menu' })
      expect(screen.queryByRole('link', { name: 'Agency' })).not.toBeInTheDocument()
      expect(container.querySelector('.brand-seal')).toBeNull()
      unmount()
    }
  })

  it('opens the organization at its chart, which its row under the entry names', async () => {
    renderApp({ path: '/org/acme/dev', node: createTestNode({ chart: 'sample' }), enrolled: true })
    const main = await screen.findByRole('navigation', { name: 'Main menu' })
    expect(await within(main).findByRole('link', { name: 'Org chart' })).toHaveAttribute('aria-current', 'page')
    await waitFor(() => expect(within(main).getByRole('link', { name: 'Organization' })).toHaveAttribute('aria-current', 'true'))
    // Besides the menu there are the tabs of the open unit, and no other way through the pages.
    expect(screen.getAllByRole('navigation').filter((nav) => !nav.classList.contains('unit-tabs'))).toEqual([main])
  })

  it('is on the entry itself where the menu is folded, which shows no row under it', async () => {
    window.localStorage.setItem('agency.menu', 'folded')
    renderApp({ path: '/settings' })
    const main = await screen.findByRole('navigation', { name: 'Main menu' })
    await within(main).findByRole('link', { name: 'Home node' })
    expect(within(main).getByRole('link', { name: 'Settings' })).toHaveAttribute('aria-current', 'page')
    window.localStorage.removeItem('agency.menu')
  })

  it('has no pages under its entries on a phone, whose bar has no room for them', async () => {
    stubMatchMedia(['(max-width: 719px)'])
    renderApp({ path: '/settings', enrolled: true })
    const main = await screen.findByRole('navigation', { name: 'Main menu' })
    await screen.findByRole('button', { name: /^Home node/ })
    expect(main.querySelector('[data-slot=sidebar-menu-sub]')).toBeNull()
    expect(within(main).getByRole('link', { name: 'Settings' })).toHaveAttribute('aria-current', 'page')
  })

  it('reads in Japanese', async () => {
    renderApp({ path: '/org', locale: 'ja' })
    const main = await screen.findByRole('navigation', { name: 'メインメニュー' })
    expect(labels(main).map((text) => text?.replace(/\d+$/, ''))).toEqual(['インボックス', 'チャット', '組織', '設定'])
    expect(screen.queryByRole('navigation', { name: /のページ$/ })).not.toBeInTheDocument()
  })
})

const entry = (menu: HTMLElement, name: RegExp | string): HTMLElement => within(menu).getByRole('link', { name })
const badgeOf = (link: HTMLElement): Element | null => link.parentElement!.querySelector('.nav-count')

describe('the counts on the entries', () => {
  it.each([false, true])('counts a pending signature in the inbox badge (phone: %s)', async (isPhone) => {
    if (isPhone) stubMatchMedia(['(max-width: 719px)'])
    const node = createTestNode({ rootChanges: [{ id: 'join', org: 'acme', receivedAt: '2026-11-24T09:00:00Z' }] })
    renderApp({ path: '/org', node, enrolled: true })
    const main = await screen.findByRole('navigation', { name: 'Main menu' })
    const inbox = await within(main).findByRole('link', { name: 'Inbox, 4 waiting for you' })
    expect(badgeOf(inbox)).toHaveTextContent('4')
  })

  it('has the icon and the word of each entry', async () => {
    renderApp({ path: '/desk' })
    const main = await screen.findByRole('navigation', { name: 'Main menu' })
    for (const link of entriesOf(main)) expect(link.querySelector('svg.icon')).not.toBeNull()
  })

  it('shows a placeholder, never a 0 or a word, while the teams are read, and puts the real number in the name once they answer', async () => {
    const node = createTestNode()
    const { client, release } = heldNode(node, [/\/teams\/app\/view$/])
    renderApp({ path: '/org', node, client, enrolled: true })
    const main = await screen.findByRole('navigation', { name: 'Main menu' })
    // The join count loads independently of the held team view.
    await waitFor(() => expect(badgeOf(entry(main, 'Organization'))).toBeNull())
    const inbox = entry(main, 'Inbox')
    expect(inbox).not.toHaveAttribute('aria-label')
    const placeholder = badgeOf(inbox)
    expect(placeholder).toHaveClass('skeleton-count')
    expect(placeholder).toHaveAttribute('aria-hidden', 'true')
    expect(placeholder).toBeEmptyDOMElement()
    await act(() => release())
    const link = await waitFor(() => {
      const found = within(main).getByRole('link', { name: /^Inbox, \d+ waiting for you$/ })
      expect(badgeOf(found)).not.toHaveClass('skeleton-count')
      expect(badgeOf(found)?.textContent).toMatch(/^\d+\+?$/)
      return found
    })
    expect(link.getAttribute('aria-label')).toMatch(/^Inbox, \d+ waiting for you$/)
    expect(badgeOf(entry(main, 'Organization'))).toBeNull()
  })

  it('shows a warning mark and no number, and says why in the name, once a team has failed to answer', async () => {
    const { client } = flakyNode([{ match: '/teams/site/view' }])
    renderApp({ path: '/org', client, enrolled: true })
    const main = await screen.findByRole('navigation', { name: 'Main menu' })
    const link = await within(main).findByRole('link', { name: 'Inbox, The inbox count cannot be read yet.' }, { timeout: 8000 })
    expect(badgeOf(link)?.classList.contains('nav-unreadable')).toBe(true)
    expect(badgeOf(link)?.textContent).toBe('')
    expect(document.title).toBe('Agency')
  })

  it('counts the browsers and apps waiting to be approved on Settings, in the name as in the badge', async () => {
    const node = createTestNode()
    renderApp({ path: '/org', node, enrolled: true })
    const main = await screen.findByRole('navigation', { name: 'Main menu' })
    await screen.findByRole('heading', { level: 1, name: 'Units' })
    expect(badgeOf(entry(main, 'Settings'))).toBeNull()
    const key = await deviceKeyOf(await generateKeyPair())
    await createApiClient((request) => node.handle(request)).calls(deviceChangeCalls).requestDevice({ label: 'Laptop', publicKey: key.publicKey })
    window.dispatchEvent(new Event('visibilitychange'))
    const link = await within(main).findByRole('link', { name: 'Settings, 1 waiting to be approved' })
    expect(badgeOf(link)?.textContent).toBe('1')
  })

  it('shows a placeholder, not a warning, on Settings while the waiting devices are read', async () => {
    const node = createTestNode()
    const { client, release } = heldNode(node, ['/api/devices'])
    renderApp({ path: '/org', node, client, enrolled: true })
    const main = await screen.findByRole('navigation', { name: 'Main menu' })
    await waitFor(() => expect(badgeOf(entry(main, 'Settings'))?.classList.contains('skeleton-count')).toBe(true))
    expect(badgeOf(entry(main, 'Settings'))?.classList.contains('nav-unreadable')).toBe(false)
    await act(() => release())
    await waitFor(() => expect(badgeOf(entry(main, 'Settings'))).toBeNull())
  })

  it('does not count the request of this browser itself among those waiting to be approved', async () => {
    // This browser is added in one org of two, so its request to be added in the other is still waiting, and is not one for this browser to approve.
    const node = createMockNode({ moreOrgs: true, deviceOrgs: ['acme', 'lab'], devices: [{ id: TEST_DEVICE_ID, label: 'Browser', publicKey: TEST_DEVICE.publicKey, in: ['acme'] }] })
    renderApp({ path: '/org', node, enrolled: true })
    const main = await screen.findByRole('navigation', { name: 'Main menu' })
    await screen.findByRole('heading', { level: 1, name: 'Units' })
    await createApiClient((request) => node.handle(request)).calls(deviceChangeCalls).requestDevice({ label: 'This browser again', publicKey: TEST_DEVICE.publicKey })
    const key = await deviceKeyOf(await generateKeyPair())
    await createApiClient((request) => node.handle(request)).calls(deviceChangeCalls).requestDevice({ label: 'Laptop', publicKey: key.publicKey })
    window.dispatchEvent(new Event('visibilitychange'))
    const link = await within(main).findByRole('link', { name: 'Settings, 1 waiting to be approved' })
    expect(badgeOf(link)?.textContent).toBe('1')
  })

  it('shows a warning mark on Settings when the waiting devices cannot be read', async () => {
    const { client } = flakyNode([{ match: '/api/devices', exact: true }])
    renderApp({ path: '/org', client, enrolled: true, retryDelays: [0, 0] })
    const main = await screen.findByRole('navigation', { name: 'Main menu' })
    const link = await within(main).findByRole('link', { name: 'Settings, The browsers and apps waiting to be approved cannot be read yet.' }, { timeout: 8000 })
    expect(badgeOf(link)?.classList.contains('nav-unreadable')).toBe(true)
  })

  it('reads the unreadable count in Japanese', async () => {
    const { client } = flakyNode([{ match: '/teams/site/view' }])
    renderApp({ path: '/org', client, enrolled: true, locale: 'ja' })
    const main = await screen.findByRole('navigation', { name: 'メインメニュー' })
    await within(main).findByRole('link', { name: 'インボックス, インボックスの件数は、まだ読めません。' }, { timeout: 8000 })
  })
})

describe('folding the menu', () => {
  const menuState = () => document.querySelector('[data-slot=sidebar]')?.getAttribute('data-state')
  afterEach(() => {
    vi.restoreAllMocks()
    window.localStorage.clear()
  })

  it('folds to its icons and opens to its words by the button above the entries, which keep their names', async () => {
    const user = userEvent.setup()
    renderApp({ path: '/desk' })
    const fold = await screen.findByRole('button', { name: 'Fold the menu' })
    expect(fold).toHaveAttribute('aria-expanded', 'true')
    expect(menuState()).toBe('expanded')
    await user.click(fold)
    expect(menuState()).toBe('collapsed')
    expect(within(screen.getByRole('navigation', { name: 'Main menu' })).getByRole('link', { name: 'Organization' })).toHaveAttribute('title', 'Organization')
    const open = screen.getByRole('button', { name: 'Open the menu' })
    expect(open).toHaveAttribute('aria-expanded', 'false')
    await user.click(open)
    expect(menuState()).toBe('expanded')
  })

  it('stays as the person left it on the next visit, on any page', async () => {
    const user = userEvent.setup()
    const first = renderApp({ path: '/settings' })
    await user.click(await screen.findByRole('button', { name: 'Fold the menu' }))
    first.unmount()
    const second = renderApp({ path: '/desk' })
    await user.click(await screen.findByRole('button', { name: 'Open the menu' }))
    second.unmount()
    renderApp({ path: '/settings' })
    await screen.findByRole('button', { name: 'Fold the menu' })
    expect(menuState()).toBe('expanded')
  })

  it('starts folded in a narrow window, and stays open there once the person opens it', async () => {
    stubMatchMedia([NARROW])
    const first = renderApp({ path: '/desk' })
    const open = await screen.findByRole('button', { name: 'Open the menu' })
    expect(menuState()).toBe('collapsed')
    await userEvent.setup().click(open)
    expect(menuState()).toBe('expanded')
    first.unmount()
    renderApp({ path: '/desk' })
    await screen.findByRole('button', { name: 'Fold the menu' })
    expect(menuState()).toBe('expanded')
  })

  it('still folds where the browser keeps nothing', async () => {
    // Only what the menu keeps: the render keeps something of its own.
    const { getItem, setItem } = Storage.prototype
    const refused = (key: string) => {
      if (key === 'agency.menu') throw new DOMException('refused', 'SecurityError')
    }
    vi.spyOn(Storage.prototype, 'getItem').mockImplementation(function (this: Storage, key) {
      refused(key)
      return getItem.call(this, key)
    })
    vi.spyOn(Storage.prototype, 'setItem').mockImplementation(function (this: Storage, key, value) {
      refused(key)
      setItem.call(this, key, value)
    })
    renderApp({ path: '/settings' })
    await userEvent.setup().click(await screen.findByRole('button', { name: 'Fold the menu' }))
    expect(menuState()).toBe('collapsed')
  })
})

describe('the account entry', () => {
  const PHONE = '(max-width: 719px)'
  const foot = () => document.querySelector('[data-slot=sidebar-footer]')

  it('is at the foot of the menu from 720 px wide, with the name beside the face', async () => {
    renderApp({ path: '/settings' })
    const main = await screen.findByRole('navigation', { name: 'Main menu' })
    const entry = await waitFor(() => within(foot() as HTMLElement).getByRole('button'))
    expect(main.contains(entry)).toBe(false)
    expect(entry.querySelector('.face')).not.toBeNull()
    expect(entry.querySelector('[data-slot=sidebar-menu-word]')?.textContent).toBe(entry.getAttribute('aria-label'))
  })

  it('stays where the viewer could not be read, for the way out: named for what it is, with no face of nobody', async () => {
    const { client } = flakyNode([{ match: '/api/me', exact: true }])
    renderApp({ path: '/settings', client, enrolled: true })
    await screen.findByRole('navigation', { name: 'Main menu' })
    await waitFor(() => expect(currentQueryClient().isFetching()).toBe(0), { timeout: 8000 })
    const entry = within(foot() as HTMLElement).getByRole('button', { name: 'Account' })
    expect(entry.querySelector('.face')).toBeNull()
  })

  it('is nowhere in the shell on a phone: it stands at the head of the settings', async () => {
    stubMatchMedia([PHONE])
    renderApp({ path: '/settings' })
    await screen.findByRole('navigation', { name: 'Main menu' })
    await act(async () => new Promise((resolve) => setTimeout(resolve, 100)))
    expect(foot()).toBeNull()
  })

  it('leaves no empty strip at the top of a phone’s pane when the page has nothing to put there', async () => {
    stubMatchMedia([PHONE])
    renderApp({ path: '/settings' })
    await screen.findByRole('navigation', { name: 'Main menu' })
    await act(async () => new Promise((resolve) => setTimeout(resolve, 100)))
    expect(document.querySelector('.shell-top')).toBeNull()
  })
})

describe('the approvals count', () => {
  it('leaves out a request of this device itself', async () => {
    const node = createTestNode()
    renderApp({ path: '/org', node, enrolled: true })
    const main = await screen.findByRole('navigation', { name: 'Main menu' })
    await screen.findByRole('heading', { level: 1, name: 'Units' })
    await createApiClient((request) => node.handle(request)).calls(deviceChangeCalls).requestDevice({ label: 'This one', publicKey: TEST_DEVICE.publicKey })
    const other = await deviceKeyOf(await generateKeyPair())
    await createApiClient((request) => node.handle(request)).calls(deviceChangeCalls).requestDevice({ label: 'Laptop', publicKey: other.publicKey })
    window.dispatchEvent(new Event('visibilitychange'))
    await within(main).findByRole('link', { name: /^Settings, \d+ waiting to be approved$/ })
    expect(within(main).getByRole('link', { name: /^Settings, / }).getAttribute('aria-label')).toBe('Settings, 1 waiting to be approved')
  })
})
