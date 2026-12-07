import { createMockWebPush } from './webPush'

const register = (events: string[], takesTeamNode: boolean, takesUnit = false): Promise<Response> | undefined => {
  const node = createMockWebPush(() => '2026-11-30T12:00:00Z', false, undefined, takesTeamNode, takesUnit)
  const body = { endpoint: 'https://push.example/x', p256dh: 'P', auth: 'A', label: 'Chrome on macOS', events }
  return node.handle(new Request('http://mock.local/api/push/subscriptions', { method: 'POST' }), new URL('http://mock.local/api/push/subscriptions'), async () => ({ body }))
}

describe('the push registration of the mock node', () => {
  it('refuses the kind `teamNode` unless the node lists `teamNodeNotices`, as an older node does', async () => {
    expect((await register(['request', 'teamNode'], false))?.status).toBe(400)
    const taken = await register(['request', 'teamNode'], true)
    expect([taken?.status, ((await taken?.json()) as { events: string[] }).events]).toEqual([200, ['request', 'teamNode']])
    expect((await register(['request', 'root'], false))?.status).toBe(200)
  })

  it('refuses the kind `unit` unless the node lists `unitNotices`, as an older node does', async () => {
    expect((await register(['request', 'unit'], true))?.status).toBe(400)
    const taken = await register(['request', 'unit'], false, true)
    expect([taken?.status, ((await taken?.json()) as { events: string[] }).events]).toEqual([200, ['request', 'unit']])
  })
})
