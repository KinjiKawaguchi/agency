import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { fakePushBrowser } from '@/test/fakePushBrowser'
import { installFakeNotification, type FakeNotifications } from '@/test/fakeNotification'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

const PATH = '/settings?item=notices'
const TITLE = 'Devices that get notifications'
const card = async () => within(await screen.findByRole('region', { name: TITLE }))
const DAY = 86_400_000

/** A node with what is registered at it through its own API, as the apps and browsers do. */
async function nodeWith(registrations: ReadonlyArray<'iphone' | 'ipad' | 'browser'>) {
  const node = createTestNode({ webPush: true })
  const api = createApiClient((request) => node.handle(request))
  if (registrations.includes('iphone')) await api.registerPushToken({ token: 'ab'.repeat(32), environment: 'production', label: 'Alice’s iPhone' })
  if (registrations.includes('ipad')) await api.registerPushToken({ token: 'cd'.repeat(32), environment: 'production', label: 'Old iPad' })
  if (registrations.includes('browser')) await api.registerPushSubscription({ endpoint: 'https://fcm.googleapis.com/fcm/send/abc', p256dh: 'P'.repeat(87), auth: 'A'.repeat(22), label: 'Firefox on Linux' })
  return node
}
type Node = Awaited<ReturnType<typeof nodeWith>>
interface Token {
  label: string
  registeredAt: string
}
/** The node, whose answer to one read is another. */
const answering = (node: Node, path: string, answer: () => Response | Promise<Response>) =>
  createApiClient(async (request) => (new URL(request.url, 'http://mock.local').pathname === path && request.method === 'GET' ? answer() : node.handle(request)))
/** The node, whose list of apps is changed on its way. */
const withTokens = (node: Node, change: (token: Token) => Partial<Token>) =>
  createApiClient(async (request) => {
    const reply = await node.handle(request)
    if (new URL(request.url, 'http://mock.local').pathname !== '/api/push/tokens' || request.method !== 'GET') return reply
    const { tokens } = (await reply.json()) as { tokens: Token[] }
    return new Response(JSON.stringify({ tokens: tokens.map((token) => ({ ...token, ...change(token) })) }), { headers: { 'content-type': 'application/json' } })
  })
const names = (list: Awaited<ReturnType<typeof card>>) => list.getAllByRole('listitem').map((row) => within(row).getAllByText(/./)[0]?.textContent)

describe('the devices that get notifications', () => {
  it('lists each browser and app by its name alone, the newest first', async () => {
    const node = await nodeWith(['iphone', 'ipad', 'browser'])
    const client = withTokens(node, (token) => (token.label === 'Alice’s iPhone' ? { registeredAt: new Date(Date.parse(token.registeredAt) - DAY).toISOString() } : {}))
    renderApp({ path: PATH, node, client, enrolled: true })
    const list = await card()
    await list.findByText('Old iPad')
    expect(names(list)).toHaveLength(3)
    expect(names(list).at(-1)).toBe('Alice’s iPhone')
    expect(list.queryByText(/Registered/)).not.toBeInTheDocument()
  })

  it('tells two of one name apart by when they were registered, one whose time cannot be read last', async () => {
    const node = await nodeWith(['iphone', 'ipad', 'browser'])
    const client = withTokens(node, (token) => ({ label: 'iPhone', registeredAt: token.label === 'Old iPad' ? token.registeredAt : 'not a time' }))
    renderApp({ path: PATH, node, client, enrolled: true })
    const list = await card()
    await list.findByText('Firefox on Linux')
    expect(list.getAllByText(/^Registered/)).toHaveLength(2)
    expect(list.getByText('Registered Time not known')).toBeInTheDocument()
    expect(list.queryByText(/not a time/)).not.toBeInTheDocument()
    expect(within(list.getAllByRole('listitem').at(-1)!).getByText('Registered Time not known')).toBeInTheDocument()
  })

  it('is not there when the node sends them nowhere, or has no Web Push to list', async () => {
    for (const node of [await nodeWith([]), createTestNode()]) {
      const view = renderApp({ path: PATH, node, enrolled: true })
      await waitFor(() => expect(screen.queryByRole('region', { name: TITLE })).not.toBeInTheDocument())
      await screen.findByRole('switch').catch(() => undefined)
      expect(screen.queryByRole('region', { name: TITLE })).not.toBeInTheDocument()
      expect(screen.queryByRole('alert')).not.toBeInTheDocument()
      view.unmount()
    }
  })

  it.each(['/api/push/tokens', '/api/push/subscriptions'])('lists none while %s has not answered, even when the other list has', async (path) => {
    const node = await nodeWith(['ipad', 'browser'])
    renderApp({ path: PATH, node, client: answering(node, path, () => new Promise<Response>(() => {})), enrolled: true })
    const list = await card()
    await new Promise((settle) => setTimeout(settle, 200))
    expect(list.queryByText(/Old iPad|Firefox/)).not.toBeInTheDocument()
    expect(document.querySelector('[aria-busy="true"] .skeleton')).not.toBeNull()
  })

  it.each(['/api/push/tokens', '/api/push/subscriptions'])('says that it could not be read when %s failed, and reads it again', async (path) => {
    const node = await nodeWith(['ipad'])
    let isBusy = true
    const client = createApiClient((request) => (isBusy && new URL(request.url, 'http://mock.local').pathname === path && request.method === 'GET' ? Promise.resolve(new Response(JSON.stringify({ error: 'Busy.' }), { status: 409 })) : node.handle(request)))
    renderApp({ path: PATH, node, client, enrolled: true })
    const list = await card()
    const alert = within(await list.findByRole('alert'))
    isBusy = false
    await userEvent.setup().click(alert.getByRole('button'))
    expect(await (await card()).findByText('Old iPad')).toBeInTheDocument()
  })

  it('stops them to an app at one press, and the node forgets it', async () => {
    const node = await nodeWith(['ipad', 'browser'])
    renderApp({ path: PATH, node, enrolled: true })
    const button = await screen.findByRole('button', { name: 'Stop notifications to Old iPad' })
    expect(button).toHaveAttribute('title', 'They come again when Agency is opened there.')
    await userEvent.setup().click(button)
    expect(await screen.findByText('Old iPad no longer gets notifications.')).toBeInTheDocument()
    expect(node.pushTokenEntries()).toHaveLength(0)
    expect(node.pushSubscriptions()).toHaveLength(1)
    await waitFor(() => expect(button).not.toBeInTheDocument())
  })

  it('stops them to another browser the same way', async () => {
    const node = await nodeWith(['browser', 'ipad'])
    renderApp({ path: PATH, node, enrolled: true })
    await userEvent.setup().click(await screen.findByRole('button', { name: 'Stop notifications to Firefox on Linux' }))
    expect(await screen.findByText('Firefox on Linux no longer gets notifications.')).toBeInTheDocument()
    expect(node.pushSubscriptions()).toHaveLength(0)
    expect(node.pushTokenEntries()).toHaveLength(1)
  })

  describe('this browser', () => {
    let fake: FakeNotifications
    beforeEach(() => {
      fake = installFakeNotification('default')
    })
    afterEach(() => fake.restore())

    it('comes and goes with the switch above, and is marked in place of a button', async () => {
      const user = userEvent.setup()
      const node = await nodeWith(['ipad'])
      renderApp({ path: PATH, node, enrolled: true, webPushBrowser: fakePushBrowser({ permission: 'granted' }).browser })
      const ofThisBrowser = { name: 'Get notifications in this browser' }
      await user.click(await screen.findByRole('switch', ofThisBrowser))
      const mark = await (await card()).findByText('This browser')
      expect(screen.getByRole('button', { name: 'Stop notifications to Old iPad' })).toBeInTheDocument()
      expect(screen.queryByRole('button', { name: /^Stop notifications to Chrome/ })).not.toBeInTheDocument()
      await user.click(screen.getByRole('switch', ofThisBrowser))
      await waitFor(() => expect(mark).not.toBeInTheDocument())
      expect(node.pushSubscriptions()).toHaveLength(0)
    })
  })

  it('says it in Japanese', async () => {
    renderApp({ path: PATH, node: await nodeWith(['ipad']), enrolled: true, locale: 'ja' })
    const list = within(await screen.findByRole('region', { name: '通知が有効なデバイス' }))
    await userEvent.setup().click(await list.findByRole('button', { name: 'Old iPadへの通知を止める' }))
    expect(await screen.findByText('Old iPadへの通知を止めました。')).toBeInTheDocument()
  })

  it('is not drawn for a hosted member, who is not offered the owner’s list of apps', async () => {
    renderApp({ path: PATH, node: createTestNode({ guest: { member: 'carol', label: 'Carol' } }), enrolled: true })
    await screen.findByRole('heading', { level: 2, name: 'Notifications' })
    expect(screen.queryByRole('region', { name: TITLE })).not.toBeInTheDocument()
  })
})
