import { screen, waitFor } from '@testing-library/react'
import { createApiClient } from '../../api/client'
import { installFakeNotification, type FakeNotifications } from '../../test/fakeNotification'
import { fakePushBrowser } from '../../test/fakePushBrowser'
import { renderApp } from '../../test/render'
import { createTestNode } from '../../test/testDevice'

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
})
