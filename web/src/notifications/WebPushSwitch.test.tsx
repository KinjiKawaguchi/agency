import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '../api/client'
import { MOCK_VAPID_KEY } from '../mock/webPush'
import { keyBytes } from '../pwa/webPush'
import { installFakeNotification, type FakeNotifications } from '../test/fakeNotification'
import { fakePushBrowser } from '../test/fakePushBrowser'
import { heldNode } from '../test/heldNode'
import { renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'

const TURN_ON = 'Turn on for a closed app'
const TURN_OFF = 'Turn off for a closed app'

describe('the switch for notifications with the app closed', () => {
  let fake: FakeNotifications
  beforeEach(() => {
    fake = installFakeNotification('default')
  })
  afterEach(() => fake.restore())

  it('is not drawn when the node has no Web Push', async () => {
    renderApp({ path: '/settings?item=notices', enrolled: true, webPushBrowser: fakePushBrowser().browser })
    await screen.findByRole('button', { name: 'Turn on notifications' })
    await waitFor(() => expect(screen.queryByText('When the app is closed')).not.toBeInTheDocument())
  })

  it('is not drawn in a browser that has no Web Push, or on an iPhone, which has the app', async () => {
    for (const browser of [fakePushBrowser({ isOffered: false }).browser, fakePushBrowser({ userAgent: 'iphone' }).browser]) {
      const { unmount } = renderApp({ path: '/settings?item=notices', node: createTestNode({ webPush: true }), enrolled: true, webPushBrowser: browser })
      await screen.findByRole('button', { name: 'Turn on notifications' })
      // What the browser can do is asked after the page is drawn, so the switch may be there for a moment before it is taken away.
      await waitFor(() => expect(screen.queryByText('When the app is closed')).not.toBeInTheDocument())
      unmount()
    }
  })

  it('asks for nothing before it is clicked, then subscribes with the node’s key and registers the browser at the node', async () => {
    const push = fakePushBrowser()
    const node = createTestNode({ webPush: true })
    const user = userEvent.setup()
    renderApp({ path: '/settings?item=notices', node, enrolled: true, webPushBrowser: push.browser })
    const button = await screen.findByRole('button', { name: TURN_ON })
    expect(push.askedPermission()).toBe(0)
    expect(push.subscribed()).toEqual([])
    await user.click(button)
    expect(await screen.findByRole('button', { name: TURN_OFF })).toBeInTheDocument()
    expect(push.askedPermission()).toBe(1)
    expect(push.subscribed()).toEqual([{ userVisibleOnly: true, applicationServerKey: keyBytes(MOCK_VAPID_KEY.publicKey) }])
    expect(node.pushSubscriptions()).toHaveLength(1)
    expect(node.pushSubscriptions()[0]).toMatchObject({ label: 'Chrome on macOS', events: ['request', 'root'], keyId: MOCK_VAPID_KEY.keyId })
    expect(screen.getByText(/The node tells this browser when something is new, with the page closed/)).toBeInTheDocument()
  })

  it('asks to hear an agent’s replies only of a node that lists `agentMessages`, which an older node would refuse', async () => {
    for (const [what, options, events] of [
      ['a node with conversations', { webPush: true, conversations: true }, ['request', 'root', 'reply']],
      ['a node without them', { webPush: true }, ['request', 'root']],
    ] as const) {
      const node = createTestNode(options)
      const user = userEvent.setup()
      const view = renderApp({ path: '/settings?item=notices', node, enrolled: true, webPushBrowser: fakePushBrowser().browser })
      await user.click(await screen.findByRole('button', { name: TURN_ON }))
      await screen.findByRole('button', { name: TURN_OFF })
      expect(node.pushSubscriptions()[0]?.events, what).toEqual(events)
      view.unmount()
    }
  })

  it('asks to hear of a team’s node only of a node that lists `teamNodeNotices`, which an older node would refuse', async () => {
    for (const [what, options, events] of [
      ['a node with the notices', { webPush: true, teamNodeNotices: true }, ['request', 'root', 'teamNode']],
      ['a node with the notices and conversations', { webPush: true, teamNodeNotices: true, conversations: true }, ['request', 'root', 'reply', 'teamNode']],
      ['a node with the notices of an agent’s unit key', { webPush: true, unitNotices: true }, ['request', 'root', 'unit']],
      ['a node that acts on a broken rule', { webPush: true, ruleActions: true }, ['request', 'root', 'rule']],
      ['a node with every notice', { webPush: true, unitNotices: true, ruleActions: true, teamNodeNotices: true, conversations: true }, ['request', 'root', 'reply', 'teamNode', 'unit', 'rule']],
      ['a node without the notices', { webPush: true }, ['request', 'root']],
    ] as const) {
      const node = createTestNode(options)
      const user = userEvent.setup()
      const view = renderApp({ path: '/settings?item=notices', node, enrolled: true, webPushBrowser: fakePushBrowser().browser })
      await user.click(await screen.findByRole('button', { name: TURN_ON }))
      // The node answers the registration, and a refusal of the kind would leave the switch off with its failure.
      await screen.findByRole('button', { name: TURN_OFF })
      expect(node.pushSubscriptions()[0]?.events, what).toEqual(events)
      view.unmount()
    }
  })

  it('tells the node again with the kind when the browser already holds a subscription, so that a node that gained the notices hears of them', async () => {
    const push = fakePushBrowser({ permission: 'granted' })
    push.holds()
    const node = createTestNode({ webPush: true, teamNodeNotices: true })
    renderApp({ path: '/settings?item=notices', node, enrolled: true, webPushBrowser: push.browser })
    await waitFor(() => expect(node.pushSubscriptions()[0]?.events).toEqual(['request', 'root', 'teamNode']))
  })

  it('does not ask again for a permission it has, and turns off at the node and at the browser', async () => {
    const push = fakePushBrowser({ permission: 'granted' })
    const node = createTestNode({ webPush: true })
    const user = userEvent.setup()
    renderApp({ path: '/settings?item=notices', node, enrolled: true, webPushBrowser: push.browser })
    await user.click(await screen.findByRole('button', { name: TURN_ON }))
    await screen.findByRole('button', { name: TURN_OFF })
    expect(push.askedPermission()).toBe(0)
    await user.click(screen.getByRole('button', { name: TURN_OFF }))
    expect(await screen.findByRole('button', { name: TURN_ON })).toBeInTheDocument()
    expect(node.pushSubscriptions()).toEqual([])
    expect(push.unsubscribed()).toBe(1)
    expect(push.subscription()).toBeNull()
  })

  it('draws nothing of its own when the person refuses: the first switch says why', async () => {
    const push = fakePushBrowser()
    push.answer('denied')
    const user = userEvent.setup()
    renderApp({ path: '/settings?item=notices', node: createTestNode({ webPush: true }), enrolled: true, webPushBrowser: push.browser })
    await user.click(await screen.findByRole('button', { name: TURN_ON }))
    await waitFor(() => expect(screen.queryByRole('button', { name: TURN_ON })).not.toBeInTheDocument())
    expect(push.subscribed()).toEqual([])
    expect(screen.queryByText('When the app is closed')).not.toBeInTheDocument()
  })

  it('is on already when this browser holds a subscription made with the node’s key, and tells the node again', async () => {
    const push = fakePushBrowser({ permission: 'granted' })
    push.holds()
    const node = createTestNode({ webPush: true })
    renderApp({ path: '/settings?item=notices', node, enrolled: true, webPushBrowser: push.browser })
    expect(await screen.findByRole('button', { name: TURN_OFF })).toBeInTheDocument()
    await waitFor(() => expect(node.pushSubscriptions()).toHaveLength(1))
    expect(push.subscribed()).toEqual([])
  })

  it('says to subscribe again when the subscription was made with a key the node no longer has, and replaces it', async () => {
    const push = fakePushBrowser({ permission: 'granted' })
    push.holds(Uint8Array.from([4, 9, 9, 9]))
    const node = createTestNode({ webPush: true })
    const user = userEvent.setup()
    renderApp({ path: '/settings?item=notices', node, enrolled: true, webPushBrowser: push.browser })
    expect(await screen.findByText(/subscribed with a key the node no longer has/)).toBeInTheDocument()
    expect(node.pushSubscriptions()).toEqual([])
    await user.click(screen.getByRole('button', { name: 'Subscribe again' }))
    expect(await screen.findByRole('button', { name: TURN_OFF })).toBeInTheDocument()
    expect(push.unsubscribed(), 'the old one goes first: a browser refuses a second key').toBe(1)
    expect(push.subscribed()).toEqual([{ userVisibleOnly: true, applicationServerKey: keyBytes(MOCK_VAPID_KEY.publicKey) }])
    expect(node.pushSubscriptions()).toHaveLength(1)
  })

  it('says what went wrong when the browser cannot subscribe, and can be tried again', async () => {
    const push = fakePushBrowser({ permission: 'granted' })
    push.failNextSubscribe('Registration failed - push service error')
    const user = userEvent.setup()
    renderApp({ path: '/settings?item=notices', node: createTestNode({ webPush: true }), enrolled: true, webPushBrowser: push.browser })
    await user.click(await screen.findByRole('button', { name: TURN_ON }))
    expect(await screen.findByRole('alert')).toHaveTextContent('Could not change it: Registration failed - push service error')
    await user.click(screen.getByRole('button', { name: TURN_ON }))
    expect(await screen.findByRole('button', { name: TURN_OFF })).toBeInTheDocument()
  })

  it('registers the renewed subscription when the worker says the browser renewed it', async () => {
    const push = fakePushBrowser({ permission: 'granted' })
    push.holds()
    const node = createTestNode({ webPush: true })
    renderApp({ path: '/settings?item=notices', node, enrolled: true, webPushBrowser: push.browser })
    await screen.findByRole('button', { name: TURN_OFF })
    await waitFor(() => expect(node.pushSubscriptions()).toHaveLength(1))
    push.holds()
    push.renewed()
    await waitFor(() => expect(node.pushSubscriptions()).toHaveLength(2), { timeout: 3_000 })
  })

  it('shows a placeholder, not "off", until the node has given its key', async () => {
    const node = createTestNode({ webPush: true })
    const { client, release } = heldNode(node, ['/api/push/vapid'])
    renderApp({ path: '/settings?item=notices', node, client, enrolled: true, webPushBrowser: fakePushBrowser().browser })
    await screen.findByRole('button', { name: 'Turn on notifications' })
    await waitFor(() => expect(document.querySelector('.push-switch .skeleton')).not.toBeNull())
    expect(screen.queryByRole('button', { name: TURN_ON })).not.toBeInTheDocument()
    release()
    expect(await screen.findByRole('button', { name: TURN_ON })).toBeInTheDocument()
  })

  it('reads in Japanese', async () => {
    renderApp({ path: '/settings?item=notices', node: createTestNode({ webPush: true }), enrolled: true, locale: 'ja', webPushBrowser: fakePushBrowser().browser })
    expect(await screen.findByRole('button', { name: '閉じているときも通知する' })).toBeInTheDocument()
    expect(screen.getByText('アプリを閉じているとき')).toBeInTheDocument()
  })

  it('asks for the permission at once inside the click, before it has read the node’s key again', async () => {
    const push = fakePushBrowser()
    const node = createTestNode({ webPush: true })
    let keyReads = 0
    // The first read of the key (when the screen opens) answers; the next one, which the click makes, never does.
    const client = createApiClient((request) => {
      const isKey = new URL(request.url, 'http://mock.local').pathname === '/api/push/vapid'
      if (isKey && (keyReads += 1) > 1) return new Promise<Response>(() => undefined)
      return node.handle(request)
    })
    const user = userEvent.setup()
    renderApp({ path: '/settings?item=notices', node, client, enrolled: true, webPushBrowser: push.browser })
    await user.click(await screen.findByRole('button', { name: TURN_ON }))
    expect(push.askedPermission(), 'asked while the key is still being read').toBe(1)
    expect(keyReads).toBe(2)
    expect(push.subscribed()).toEqual([])
  })
})

describe('a subscription the browser holds, wherever the viewer is', () => {
  let fake: FakeNotifications
  beforeEach(() => {
    fake = installFakeNotification('granted')
  })
  afterEach(() => fake.restore())

  it('is registered at the node by any page of the app, not only the Devices screen', async () => {
    const push = fakePushBrowser({ permission: 'granted' })
    push.holds()
    const node = createTestNode({ webPush: true })
    renderApp({ path: '/org', node, enrolled: true, webPushBrowser: push.browser })
    await waitFor(() => expect(node.pushSubscriptions()).toHaveLength(1))
  })

  it('is registered again when the worker says the browser renewed it, with the app open anywhere', async () => {
    const push = fakePushBrowser({ permission: 'granted' })
    push.holds()
    const node = createTestNode({ webPush: true })
    renderApp({ path: '/org', node, enrolled: true, webPushBrowser: push.browser })
    await waitFor(() => expect(node.pushSubscriptions()).toHaveLength(1))
    push.holds()
    push.renewed()
    await waitFor(() => expect(node.pushSubscriptions()).toHaveLength(2))
  })

  it('asks the node for nothing when the browser holds no subscription or has no permission', async () => {
    const paths: string[] = []
    const node = createTestNode({ webPush: true })
    const client = createApiClient((request) => (paths.push(new URL(request.url, 'http://mock.local').pathname), node.handle(request)))
    renderApp({ path: '/org', node, client, enrolled: true, webPushBrowser: fakePushBrowser({ permission: 'granted' }).browser })
    await screen.findByRole('heading', { level: 1, name: 'Units' })
    const refused = fakePushBrowser({ permission: 'denied' })
    refused.holds()
    renderApp({ path: '/org', node, client, enrolled: true, webPushBrowser: refused.browser })
    await screen.findAllByRole('heading', { level: 1, name: 'Units' })
    expect(paths.filter((path) => path.startsWith('/api/push'))).toEqual([])
    expect(node.pushSubscriptions()).toEqual([])
  })

  it('does not ask the viewer for anything to register it', async () => {
    const push = fakePushBrowser({ permission: 'granted' })
    push.holds()
    const node = createTestNode({ webPush: true })
    renderApp({ path: '/org', node, enrolled: true, webPushBrowser: push.browser })
    await waitFor(() => expect(node.pushSubscriptions()).toHaveLength(1))
    expect([push.askedPermission(), push.subscribed()]).toEqual([0, []])
  })

  describe('when the push service of the browser does not take the notices', () => {
    async function openedAgainAfter(delivery: Parameters<ReturnType<typeof createTestNode>['recordPushDelivery']>[1] | undefined) {
      const push = fakePushBrowser({ permission: 'granted' })
      push.holds()
      const node = createTestNode({ webPush: true })
      const first = renderApp({ path: '/settings?item=notices', node, enrolled: true, webPushBrowser: push.browser })
      await waitFor(() => expect(node.pushSubscriptions()).toHaveLength(1))
      await screen.findByRole('button', { name: TURN_OFF })
      first.unmount()
      if (delivery !== undefined) node.recordPushDelivery(node.pushSubscriptions()[0]!.id, delivery)
      renderApp({ path: '/settings?item=notices', node, enrolled: true, webPushBrowser: push.browser })
      await screen.findByRole('button', { name: TURN_OFF })
    }

    it('says plainly that the last notice was not taken, when, and why, and when one last was', async () => {
      await openedAgainAfter({ lastSucceededAt: '2026-11-24T09:00:00Z', lastFailure: { at: '2026-11-24T11:00:00Z', reason: 'push.example answered 503' } })
      const status = await screen.findByText(/did not take the last notice/)
      expect(status).toHaveTextContent('did not take the last notice')
      expect(status).toHaveTextContent('push.example answered 503')
      expect(status).toHaveTextContent('The last notice it took was at')
    })

    it('says it has taken none when it has taken none, and not that it took one at a zero time', async () => {
      await openedAgainAfter({ lastFailure: { at: '2026-11-24T11:00:00Z', reason: 'push.example could not be reached' } })
      const status = await screen.findByText(/did not take the last notice/)
      expect(status).toHaveTextContent('It has taken none yet.')
      expect(status).not.toHaveTextContent('The last notice it took')
    })

    it('says nothing of it when the last failure is older than a notice it took, or when nothing is known', async () => {
      await openedAgainAfter({ lastSucceededAt: '2026-11-24T12:00:00Z', lastFailure: { at: '2026-11-24T11:00:00Z', reason: 'push.example answered 503' } })
      expect(screen.queryByText(/did not take/)).not.toBeInTheDocument()
      expect(screen.queryByText(/The last notice it took|It has taken none/)).not.toBeInTheDocument()
    })

    it('says nothing of it for a browser the node has sent nothing to', async () => {
      await openedAgainAfter(undefined)
      expect(screen.queryByText(/did not take|It has taken none/)).not.toBeInTheDocument()
    })

    it('reads in Japanese', async () => {
      const push = fakePushBrowser({ permission: 'granted' })
      push.holds()
      const node = createTestNode({ webPush: true })
      const first = renderApp({ path: '/settings?item=notices', node, enrolled: true, webPushBrowser: push.browser, locale: 'ja' })
      await waitFor(() => expect(node.pushSubscriptions()).toHaveLength(1))
      await screen.findByRole('button', { name: /閉じているときの通知をやめる/ })
      first.unmount()
      node.recordPushDelivery(node.pushSubscriptions()[0]!.id, { lastFailure: { at: '2026-11-24T11:00:00Z', reason: 'push.example answered 503' } })
      renderApp({ path: '/settings?item=notices', node, enrolled: true, webPushBrowser: push.browser, locale: 'ja' })
      const status = await screen.findByText(/最後の通知を受け付けませんでした/)
      expect(status).toHaveTextContent('最後の通知を受け付けませんでした')
      expect(status).toHaveTextContent('まだ 1 件も受け付けていません')
    })
  })
})
