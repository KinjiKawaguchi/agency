import { screen, waitFor, within } from '@testing-library/react'
import { createApiClient } from '../api/client'
import { deviceKeyOf, generateKeyPair } from '../device/deviceKey'
import { flakyNode } from '../test/flakyNode'
import { heldNode } from '../test/heldNode'
import { currentQueryClient, renderApp } from '../test/render'
import { createMockNode } from '../mock/node'
import { createTestNode, TEST_DEVICE, TEST_DEVICE_ID } from '../test/testDevice'
import { act } from '@testing-library/react'
import { deviceChangeCalls } from '../api/calls/deviceChanges'

/** A browser whose window is as wide as the queries asked for say. */
function stubMatchMedia(matching: readonly string[]): void {
  Object.defineProperty(window, 'matchMedia', {
    value: (query: string) => ({ matches: matching.includes(query), media: query, addEventListener: () => undefined, removeEventListener: () => undefined }),
    configurable: true,
  })
}

afterEach(() => Reflect.deleteProperty(window, 'matchMedia'))

const labels = (menu: HTMLElement): (string | null)[] => within(menu).getAllByRole('link').map((link) => link.textContent)

describe('the menus', () => {
  it('has four entries, in this order: the inbox, talk, the organization and settings', async () => {
    renderApp({ path: '/desk' })
    const main = await screen.findByRole('navigation', { name: 'Main menu' })
    expect(labels(main).map((text) => text?.replace(/\d+$/, ''))).toEqual(['Inbox', 'Talk', 'Organization', 'Settings'])
  })

  it('draws no Agency mark in the frame, wide or narrow: the entries come first in the rail and the bar', async () => {
    for (const matching of [[], ['(max-width: 719px)']]) {
      stubMatchMedia(matching)
      const { container, unmount } = renderApp({ path: '/desk' })
      const main = await screen.findByRole('navigation', { name: 'Main menu' })
      const frame = main.parentElement as HTMLElement
      expect(frame.firstElementChild).toBe(main)
      expect(screen.queryByRole('link', { name: 'Agency' })).not.toBeInTheDocument()
      expect(container.querySelector('.brand-seal')).toBeNull()
      unmount()
    }
  })

  it('opens the organization at its units, with no menu of its own', async () => {
    renderApp({ path: '/org/acme/dev', node: createTestNode({ chart: 'sample' }), enrolled: true })
    const main = await screen.findByRole('navigation', { name: 'Main menu' })
    expect(within(main).getByRole('link', { name: 'Organization' })).toHaveAttribute('aria-current', 'page')
    expect(screen.queryByRole('navigation', { name: /pages$/ })).not.toBeInTheDocument()
  })

  it('keeps the organization current on the evaluation page, which has no menu item, and draws no menu of its pages', async () => {
    renderApp({ path: '/evaluation' })
    const main = await screen.findByRole('navigation', { name: 'Main menu' })
    expect(within(main).getByRole('link', { name: 'Organization' })).toHaveAttribute('aria-current', 'page')
    expect(within(main).getByRole('link', { name: 'Settings' })).not.toHaveAttribute('aria-current')
    expect(screen.queryByRole('navigation', { name: /pages$/ })).not.toBeInTheDocument()
  })

  it('has no menu of its own on an entry that is one page', async () => {
    renderApp({ path: '/settings' })
    const main = await screen.findByRole('navigation', { name: 'Main menu' })
    expect(within(main).getByRole('link', { name: 'Settings' })).toHaveAttribute('aria-current', 'page')
    expect(screen.queryByRole('navigation', { name: /pages$/ })).not.toBeInTheDocument()
  })

  it('reads in Japanese', async () => {
    renderApp({ path: '/org', locale: 'ja' })
    const main = await screen.findByRole('navigation', { name: 'メインメニュー' })
    expect(labels(main).map((text) => text?.replace(/\d+$/, ''))).toEqual(['インボックス', '会話', '組織', '設定'])
    expect(screen.queryByRole('navigation', { name: /のページ$/ })).not.toBeInTheDocument()
  })
})

const entry = (menu: HTMLElement, name: RegExp | string): HTMLElement => within(menu).getByRole('link', { name })
const badgeOf = (link: HTMLElement): Element | null => link.querySelector('.nav-slot > .nav-count')

describe('the counts on the entries', () => {
  it('has the icon and the word of each entry, and the room of a count only on the two that carry one', async () => {
    renderApp({ path: '/desk' })
    const main = await screen.findByRole('navigation', { name: 'Main menu' })
    for (const link of within(main).getAllByRole('link')) expect(link.querySelector('svg.icon')).not.toBeNull()
    expect(within(main).getAllByRole('link').map((link) => link.querySelector('.nav-slot') !== null)).toEqual([true, false, false, true])
  })

  it('shows a placeholder, never a 0 or a word, while the teams are read, and puts the real number in the name once they answer', async () => {
    const node = createTestNode()
    const { client, release } = heldNode(node, [/\/teams\/app\/view$/])
    renderApp({ path: '/org', node, client, enrolled: true })
    const main = await screen.findByRole('navigation', { name: 'Main menu' })
    await waitFor(() => expect(main.querySelector('.nav-count.skeleton-count')).not.toBeNull())
    expect(entry(main, 'Inbox')).not.toHaveAttribute('aria-label')
    expect(main.querySelector('.skeleton-count')?.getAttribute('aria-hidden')).toBe('true')
    await act(() => release())
    const link = await waitFor(() => {
      const found = within(main).getByRole('link', { name: /^Inbox, \d+ waiting for your answer$/ })
      expect(badgeOf(found)?.textContent).toMatch(/^\d+\+?$/)
      return found
    })
    expect(link.getAttribute('aria-label')).toMatch(/^Inbox, \d+ waiting for your answer$/)
  })

  it('shows a warning mark and no number, and says why in the name, once a team has failed to answer', async () => {
    const { client } = flakyNode([{ match: '/teams/site/view' }])
    renderApp({ path: '/org', client, enrolled: true })
    const main = await screen.findByRole('navigation', { name: 'Main menu' })
    const link = await within(main).findByRole('link', { name: 'Inbox, The requests waiting for your answer cannot be read yet.' }, { timeout: 8000 })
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
    await waitFor(() => expect(entry(main, 'Settings').querySelector('.nav-count.skeleton-count')).not.toBeNull())
    expect(badgeOf(entry(main, 'Settings'))?.classList.contains('nav-unreadable')).toBe(false)
    await act(() => release())
    await waitFor(() => expect(entry(main, 'Settings').querySelector('.skeleton-count')).toBeNull())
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
    await within(main).findByRole('link', { name: 'インボックス, あなたの返事を待っているリクエストは、まだ読めません。' }, { timeout: 8000 })
  })
})

describe('the account face', () => {
  const PHONE = '(max-width: 719px)'

  it('is at the foot of the rail from 720 px wide, outside the menu', async () => {
    renderApp({ path: '/settings' })
    const main = await screen.findByRole('navigation', { name: 'Main menu' })
    const face = await waitFor(() => {
      const found = document.querySelector('.rail > .me-face')
      if (found === null) throw new Error('no face in the rail yet')
      return found
    })
    expect(main.contains(face)).toBe(false)
    expect(document.querySelector('.shell-top .me-face')).toBeNull()
  })

  it('opens the account’s row of the settings from the rail', async () => {
    renderApp({ path: '/settings' })
    const face = await waitFor(() => {
      const found = document.querySelector('.rail > .me-face')
      if (found === null) throw new Error('no face in the rail yet')
      return found
    })
    expect(face).toHaveAttribute('href', '/settings?item=account')
  })

  it('is not drawn where the viewer could not be read: the foot of the rail is empty, not a face of nobody', async () => {
    const { client } = flakyNode([{ match: '/api/me', exact: true }])
    renderApp({ path: '/settings', client, enrolled: true })
    await screen.findByRole('navigation', { name: 'Main menu' })
    await waitFor(() => expect(currentQueryClient().isFetching()).toBe(0), { timeout: 8000 })
    expect(document.querySelector('.me-face')).toBeNull()
  })

  it('is nowhere in the shell on a phone: it is the first row of the settings', async () => {
    stubMatchMedia([PHONE])
    renderApp({ path: '/settings' })
    await screen.findByRole('navigation', { name: 'Main menu' })
    await act(async () => new Promise((resolve) => setTimeout(resolve, 100)))
    expect(document.querySelector('.me-face')).toBeNull()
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
