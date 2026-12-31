import { act, fireEvent, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { MOCK_VAPID_KEY } from '@/mock/webPush'
import { keyBytes } from '@/shared/web-push'
import { installFakeNotification, type FakeNotifications } from '@/test/fakeNotification'
import { fakePushBrowser, type FakePush } from '@/test/fakePushBrowser'
import { heldNode } from '@/test/heldNode'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

type Node = ReturnType<typeof createTestNode>
type Options = Omit<Parameters<typeof renderApp>[0], 'path' | 'enrolled' | 'webPushBrowser'>

const theSwitch = () => screen.findByRole('switch', { name: 'Get notifications in this browser' })
const whenClosed = () => screen.findByRole('switch', { name: 'Get them while Agency is closed too' })
const open = (push: FakePush, options: Options = {}) => renderApp({ path: '/settings?item=notices', enrolled: true, webPushBrowser: push.browser, ...options })
const allowed = () => fakePushBrowser({ permission: 'granted' })
const chosen = () => window.localStorage.getItem('agency.osNotices')
/** On at the node too: until then the switch only stands where it was put. */
const registered = (node: Node) => waitFor(() => expect(node.pushSubscriptions()).toHaveLength(1))

describe('the switch for the notifications of this browser', () => {
  let fake: FakeNotifications
  beforeEach(() => {
    fake = installFakeNotification('default')
  })
  afterEach(() => {
    fake.restore()
    vi.restoreAllMocks()
  })

  it('asks for nothing before it is pressed, then for the permission, and is told by the page and by the node, also after a reload', async () => {
    const push = fakePushBrowser()
    const node = createTestNode({ webPush: true })
    const user = userEvent.setup()
    const first = open(push, { node })
    const button = await theSwitch()
    expect(button).not.toBeChecked()
    expect([fake.asked(), push.askedPermission(), push.subscribed()]).toEqual([0, 0, []])
    await user.click(button)
    expect(button).toBeChecked()
    await registered(node)
    expect(fake.asked()).toBe(1)
    expect(chosen()).toBe('on')
    expect(push.subscribed()).toEqual([{ userVisibleOnly: true, applicationServerKey: keyBytes(MOCK_VAPID_KEY.publicKey) }])
    expect(node.pushSubscriptions()[0]).toMatchObject({ label: 'Chrome on macOS', events: ['request', 'root'], keyId: MOCK_VAPID_KEY.keyId })
    expect(screen.queryByText('They come only while Agency is open.')).not.toBeInTheDocument()
    first.unmount()
    open(push, { node })
    expect(await theSwitch()).toBeChecked()
  })

  it('is told by neither once it is turned off', async () => {
    const push = allowed()
    const node = createTestNode({ webPush: true })
    const user = userEvent.setup()
    open(push, { node })
    await user.click(await theSwitch())
    await registered(node)
    await waitFor(() => expect(push.subscription()).not.toBeNull())
    await user.click(await theSwitch())
    await waitFor(() => expect(push.subscription()).toBeNull())
    expect(await theSwitch()).not.toBeChecked()
    expect(chosen()).toBeNull()
    expect(node.pushSubscriptions()).toEqual([])
    expect(push.unsubscribed()).toBe(1)
  })

  it('takes no second press while the first is on its way', async () => {
    const push = allowed()
    const node = createTestNode({ webPush: true })
    let keyReads = 0
    // The first read of the key (when the page opens) answers; the next one, which the press makes, never does.
    const client = createApiClient((request) => {
      const isKey = new URL(request.url, 'http://mock.local').pathname === '/api/push/vapid'
      if (isKey && (keyReads += 1) > 1) return new Promise<Response>(() => undefined)
      return node.handle(request)
    })
    const user = userEvent.setup()
    open(push, { node, client })
    await user.click(await theSwitch())
    expect(fake.asked(), 'the permission is asked for inside the press, while the key is still being read').toBe(1)
    expect(keyReads).toBe(2)
    expect(push.subscribed()).toEqual([])
    await user.click(await theSwitch())
    expect(await theSwitch()).toBeChecked()
    expect(chosen()).toBe('on')
  })

  it('says that they come only while the app is open where nothing can tell this browser when it is closed', async () => {
    for (const [push, node] of [
      [fakePushBrowser({ isOffered: false }), createTestNode({ webPush: true })],
      [fakePushBrowser({ userAgent: 'iphone' }), createTestNode({ webPush: true })],
      [allowed(), createTestNode()],
    ] as const) {
      fake.setPermission('default')
      window.localStorage.clear()
      const view = open(push, { node })
      await userEvent.setup().click(await theSwitch())
      expect(await screen.findByText('They come only while Agency is open.')).toBeInTheDocument()
      expect(await theSwitch()).toBeChecked()
      expect(push.subscribed()).toEqual([])
      view.unmount()
    }
  })

  it('has a switch of its own for the time Agency is closed, off for a viewer who had turned on only those of the open page', async () => {
    fake.setPermission('granted')
    window.localStorage.setItem('agency.osNotices', 'on')
    const node = createTestNode({ webPush: true })
    open(allowed(), { node })
    expect(await whenClosed()).not.toBeChecked()
    expect(node.pushSubscriptions()).toEqual([])
    await userEvent.setup().click(await whenClosed())
    await registered(node)
    expect(await whenClosed()).toBeChecked()
  })

  it('goes on telling by the open page when only those of the time it is closed are turned off, and keeps that choice when all are turned off and on', async () => {
    const push = allowed()
    const node = createTestNode({ webPush: true })
    const user = userEvent.setup()
    open(push, { node })
    await user.click(await theSwitch())
    await registered(node)
    await waitFor(() => expect(push.subscription()).not.toBeNull())
    await user.click(await whenClosed())
    await waitFor(() => expect(node.pushSubscriptions()).toEqual([]))
    await waitFor(() => expect(push.subscription()).toBeNull())
    expect(await theSwitch()).toBeChecked()
    expect(await whenClosed()).not.toBeChecked()
    await user.click(await theSwitch())
    await waitFor(() => expect(screen.queryByRole('switch', { name: 'Get them while Agency is closed too' })).not.toBeInTheDocument())
    await user.click(await theSwitch())
    expect(await whenClosed()).not.toBeChecked()
    expect(chosen()).toBe('on')
    expect(push.subscribed()).toHaveLength(1)
    await user.click(await whenClosed())
    await registered(node)
    expect(window.localStorage.getItem('agency.noticesWhenClosed')).toBeNull()
  })

  it('turns on those of the open page when a browser that only its push service told turns that off', async () => {
    fake.setPermission('granted')
    const push = allowed()
    push.holds()
    const node = createTestNode({ webPush: true })
    open(push, { node })
    await registered(node)
    await userEvent.setup().click(await whenClosed())
    await waitFor(() => expect(node.pushSubscriptions()).toEqual([]))
    expect(chosen()).toBe('on')
    expect(await theSwitch()).toBeChecked()
  })

  it('stays off, and says how to allow them, when the person refuses the permission', async () => {
    fake.answer('denied')
    vi.spyOn(navigator, 'vendor', 'get').mockReturnValue('')
    const push = fakePushBrowser()
    open(push, { node: createTestNode({ webPush: true }) })
    await userEvent.setup().click(await theSwitch())
    expect(await screen.findByText('The browser blocks notifications.')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'The browser blocks notifications. Details' })).toBeInTheDocument()
    expect(await theSwitch()).not.toBeChecked()
    expect(screen.getByText('Set the notifications of this site to “Allow” in the browser’s settings.')).toBeInTheDocument()
    expect(await theSwitch()).toHaveAttribute('aria-disabled', 'true')
    expect(push.askedPermission()).toBe(0)
    expect(chosen()).toBeNull()
  })

  it('cannot be turned on in a browser that has no notifications', async () => {
    fake.restore()
    Object.defineProperty(globalThis, 'Notification', { value: undefined, configurable: true, writable: true })
    open(fakePushBrowser({ isOffered: false }))
    expect(await screen.findByText('This browser does not support notifications.')).toBeInTheDocument()
    expect(await theSwitch()).toHaveAttribute('aria-disabled', 'true')
  })

  it('is on already when this browser holds a subscription made with the node’s key', async () => {
    const push = allowed()
    push.holds()
    const node = createTestNode({ webPush: true })
    open(push, { node })
    expect(await theSwitch()).toBeChecked()
    await registered(node)
    expect(push.subscribed()).toEqual([])
  })

  it('says that nothing comes when the subscription was made with a key the node no longer has, and starts them again', async () => {
    const push = allowed()
    push.holds(Uint8Array.from([4, 9, 9, 9]))
    const node = createTestNode({ webPush: true })
    open(push, { node })
    expect(await screen.findByText('Notifications have stopped coming.')).toBeInTheDocument()
    expect(node.pushSubscriptions()).toEqual([])
    await userEvent.setup().click(screen.getByRole('button', { name: 'Resume notifications' }))
    await registered(node)
    expect(push.unsubscribed(), 'the old one goes first: a browser refuses a second key').toBe(1)
    await waitFor(() => expect(screen.queryByText('Notifications have stopped coming.')).not.toBeInTheDocument())
  })

  it('says what the browser said when it could not subscribe, and tries again at the next press', async () => {
    const push = allowed()
    push.failNextSubscribe('Registration failed - push service error')
    const node = createTestNode({ webPush: true })
    const user = userEvent.setup()
    open(push, { node })
    await user.click(await theSwitch())
    expect(await screen.findByText('Could not turn them on.')).toBeInTheDocument()
    expect(screen.getByText('The browser said: Registration failed - push service error')).toBeInTheDocument()
    expect(await theSwitch(), 'the open page still tells the viewer').toBeChecked()
    expect(await whenClosed()).not.toBeChecked()
    await user.click(await whenClosed())
    await registered(node)
    await waitFor(() => expect(screen.queryByText('Could not turn them on.')).not.toBeInTheDocument())
  })

  it.each([
    ['en', 'Get notifications in this browser', 'Get them while Agency is closed too', 'Could not turn them on.', 'The browser didn’t finish setting up notifications in time.'],
    ['ja', 'このブラウザで通知を受け取る', 'Agencyを閉じている間も受け取る', 'オンにできませんでした。', 'ブラウザで通知の準備が時間内に終わりませんでした。'],
  ] as const)('stops waiting for the browser worker and lets its notification controls be used again (%s)', async (locale, receive, closed, notOn, reason) => {
    const push = allowed()
    const node = createTestNode({ webPush: true })
    const user = userEvent.setup()
    open(push, { node, locale })
    const toggle = await screen.findByRole('switch', { name: receive })
    const ready = push.browser.registration
    let release!: (registration: Awaited<ReturnType<typeof ready>>) => void
    const pending = new Promise<Awaited<ReturnType<typeof ready>>>((resolve) => { release = resolve })
    const registration = vi.spyOn(push.browser, 'registration').mockReturnValue(pending)
    vi.spyOn(push.browser, 'currentRegistration').mockImplementation(ready)

    vi.useFakeTimers()
    try {
      await act(async () => { fireEvent.click(toggle) })
      expect(registration).toHaveBeenCalled()
      await act(() => vi.advanceTimersByTimeAsync(9_999))
      expect(screen.queryByText(notOn)).toBeNull()
      await act(() => vi.advanceTimersByTimeAsync(1))
      expect(screen.getByText(notOn)).toBeInTheDocument()
      expect(screen.getByText(reason)).toBeInTheDocument()
    } finally {
      vi.useRealTimers()
    }

    const waits = registration.mock.calls.length
    await user.click(toggle)
    await waitFor(() => expect(screen.queryByText(notOn)).toBeNull())
    expect(registration).toHaveBeenCalledTimes(waits)
    await act(async () => { release(await ready()) })
    expect(push.subscribed()).toHaveLength(0)

    registration.mockImplementation(ready)
    await user.click(toggle)
    await registered(node)
    expect(await screen.findByRole('switch', { name: closed })).toBeChecked()
  })

  it('turns the browser off and shows when the node still has its registration', async () => {
    const push = allowed()
    const node = createTestNode({ webPush: true })
    const client = createApiClient((request) => (request.method === 'DELETE' ? Promise.resolve(new Response(JSON.stringify({ error: 'The node is busy.' }), { status: 503 })) : node.handle(request)))
    const user = userEvent.setup()
    open(push, { node, client })
    await user.click(await theSwitch())
    await registered(node)
    await waitFor(() => expect(push.subscription()).not.toBeNull())
    await user.click(await theSwitch())
    expect(await screen.findByText('Notifications while Agency is closed are off in this browser. The node could not remove its registration.')).toBeInTheDocument()
    expect(screen.queryByText(/The node is busy/)).not.toBeInTheDocument()
    expect(await theSwitch()).not.toBeChecked()
    expect(push.subscription()).toBeNull()
  })

  it.each(['registration', 'offline'] as const)('offers to stop browser delivery when %s leaves the node unread', async (during) => {
    const push = allowed()
    push.holds()
    const node = createTestNode({ webPush: true })
    const client = createApiClient((request) => {
      const path = new URL(request.url).pathname
      if (during === 'offline' && path === '/api/push/vapid') return Promise.reject(new TypeError('Failed to fetch'))
      if (during === 'registration' && path === '/api/push/subscriptions' && request.method === 'POST') {
        return Promise.resolve(Response.json({ error: 'this browser is registered for someone else on this node' }, { status: 409 }))
      }
      return node.handle(request)
    })
    open(push, { node, client })
    const stop = await screen.findByRole('button', { name: 'Stop notifications while Agency is closed' })
    await userEvent.click(stop)
    await waitFor(() => expect(push.subscription()).toBeNull())
    expect(push.unsubscribed()).toBe(1)
    expect(await theSwitch()).not.toBeChecked()
  })

  it('shows no switch until the node has given its key', async () => {
    const node = createTestNode({ webPush: true })
    const { client, release } = heldNode(node, ['/api/push/vapid'])
    open(fakePushBrowser(), { node, client })
    await screen.findByRole('heading', { level: 2, name: 'Notifications' })
    expect(screen.queryByRole('switch')).not.toBeInTheDocument()
    release()
    expect(await theSwitch()).not.toBeChecked()
  })

  it('says that it could not be read, not that it is off, and reads it again', async () => {
    const node = createTestNode({ webPush: true })
    let isBusy = true
    const client = createApiClient((request) => (isBusy && new URL(request.url, 'http://mock.local').pathname === '/api/push/vapid' ? Promise.resolve(new Response('{}', { status: 503 })) : node.handle(request)))
    open(fakePushBrowser(), { node, client })
    expect(await screen.findByText('The node could not answer just now. Try again in a moment.')).toBeInTheDocument()
    expect(screen.queryByRole('switch')).not.toBeInTheDocument()
    isBusy = false
    await userEvent.setup().click(screen.getByRole('button', { name: 'Load again' }))
    expect(await theSwitch()).not.toBeChecked()
  })

  it.each([
    ['a node with conversations', { conversations: true }, ['request', 'root', 'reply']],
    ['a node with the notices of a team’s node', { teamNodeNotices: true }, ['request', 'root', 'teamNode']],
    ['a node with the notices of an agent’s unit key', { unitNotices: true }, ['request', 'root', 'unit']],
    ['a node that acts on a broken rule', { ruleActions: true }, ['request', 'root', 'rule']],
    ['a node with every notice', { unitNotices: true, ruleActions: true, teamNodeNotices: true, conversations: true }, ['request', 'root', 'reply', 'teamNode', 'unit', 'rule']],
    ['a node without them', {}, ['request', 'root']],
  ] as const)('asks to hear only of what the node lists, since an older one refuses a kind it does not know: %s', async (_, options, events) => {
    const node = createTestNode({ webPush: true, ...options })
    open(fakePushBrowser(), { node })
    await userEvent.setup().click(await theSwitch())
    await registered(node)
    expect(node.pushSubscriptions()[0]?.events).toEqual(events)
  })

  it('tells the node again with the kinds when the browser already holds a subscription, so that a node that gained the notices hears of them', async () => {
    const push = allowed()
    push.holds()
    const node = createTestNode({ webPush: true, teamNodeNotices: true })
    open(push, { node })
    await waitFor(() => expect(node.pushSubscriptions()[0]?.events).toEqual(['request', 'root', 'teamNode']))
  })

  it('registers the renewed subscription when the worker says the browser renewed it', async () => {
    const push = allowed()
    push.holds()
    const node = createTestNode({ webPush: true })
    open(push, { node })
    await registered(node)
    await theSwitch()
    push.holds()
    push.renewed()
    await waitFor(() => expect(node.pushSubscriptions()).toHaveLength(2), { timeout: 3_000 })
  })

  describe('when the push service of the browser does not take the notices', () => {
    async function openedAgainAfter(delivery: Parameters<Node['recordPushDelivery']>[1], locale: 'en' | 'ja' = 'en') {
      const push = allowed()
      push.holds()
      const node = createTestNode({ webPush: true })
      const first = open(push, { node })
      await registered(node)
      first.unmount()
      node.recordPushDelivery(node.pushSubscriptions()[0]!.id, delivery)
      open(push, { node, locale })
      for (const one of await screen.findAllByRole('switch')) expect(one).toBeChecked()
    }

    it('says that the last one did not arrive, and behind the ⓘ when and which service did not accept it', async () => {
      await openedAgainAfter({ lastFailure: { at: '2026-11-24T11:00:00Z', reason: 'push.example answered 503' } })
      expect(await screen.findByText('The last notification did not arrive.')).toBeInTheDocument()
      expect(screen.getByText(/^The notification service run by Google did not accept the notification from Nov 24/)).toBeInTheDocument()
    })

    it('says nothing of it when the last failure is older than one it took', async () => {
      await openedAgainAfter({ lastSucceededAt: '2026-11-24T12:00:00Z', lastFailure: { at: '2026-11-24T11:00:00Z', reason: 'push.example answered 503' } })
      expect(screen.queryByText('The last notification did not arrive.')).not.toBeInTheDocument()
    })

    it('reads in Japanese', async () => {
      await openedAgainAfter({ lastFailure: { at: '2026-11-24T11:00:00Z', reason: 'push.example answered 503' } }, 'ja')
      expect(screen.getByRole('switch', { name: 'このブラウザで通知を受け取る' })).toBeChecked()
      expect(await screen.findByText('最後の通知が届きませんでした。')).toBeInTheDocument()
      expect(screen.getByText(/の通知を、Googleの通知サービスが受け付けませんでした。/)).toBeInTheDocument()
    })
  })
})
