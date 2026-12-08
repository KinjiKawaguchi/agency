import { createMockWebPush, type ListedKind } from './webPush'

const register = (events: string[], ...takes: ListedKind[]): Promise<Response> | undefined => {
  const node = createMockWebPush(() => '2026-11-30T12:00:00Z', false, undefined, new Set(takes))
  const body = { endpoint: 'https://push.example/x', p256dh: 'P', auth: 'A', label: 'Chrome on macOS', events }
  return node.handle(new Request('http://mock.local/api/push/subscriptions', { method: 'POST' }), new URL('http://mock.local/api/push/subscriptions'), async () => ({ body }))
}

describe('the push registration of the mock node', () => {
  it('refuses the kind `teamNode` unless the node lists `teamNodeNotices`, as an older node does', async () => {
    expect((await register(['request', 'teamNode']))?.status).toBe(400)
    const taken = await register(['request', 'teamNode'], 'teamNode')
    expect([taken?.status, ((await taken?.json()) as { events: string[] }).events]).toEqual([200, ['request', 'teamNode']])
    expect((await register(['request', 'root']))?.status).toBe(200)
  })

  it('refuses the kind `unit` unless the node lists `unitNotices`, as an older node does', async () => {
    expect((await register(['request', 'unit'], 'teamNode'))?.status).toBe(400)
    const taken = await register(['request', 'unit'], 'unit')
    expect([taken?.status, ((await taken?.json()) as { events: string[] }).events]).toEqual([200, ['request', 'unit']])
  })

  it('refuses the kind `rule` unless the node lists `ruleActions`, as an older node does', async () => {
    expect((await register(['request', 'rule'], 'teamNode', 'unit'))?.status).toBe(400)
    const taken = await register(['request', 'rule'], 'rule')
    expect([taken?.status, ((await taken?.json()) as { events: string[] }).events]).toEqual([200, ['request', 'rule']])
  })
})
