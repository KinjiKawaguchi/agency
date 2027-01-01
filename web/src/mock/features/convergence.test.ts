import { createMockNode } from '../node'

const get = (node: ReturnType<typeof createMockNode>, path: string) => node.handle(new Request(`http://mock.local${path}`))

describe('the mock node’s convergence route', () => {
  it('lists the capability and answers a node of each state for an org of the account, the home node first', async () => {
    const node = createMockNode({ convergence: true })
    expect(((await (await get(node, '/api/about')).json()) as { capabilities: string[] }).capabilities).toContain('convergence')
    const answer = (await (await get(node, '/api/orgs/acme/convergence')).json()) as { org: string; nodes: Array<{ isHome: boolean; state: string; isLate?: boolean }> }
    expect(answer.org).toBe('acme')
    expect(answer.nodes.map((one) => [one.isHome, one.state, one.isLate])).toEqual([
      [true, 'read', false],
      [false, 'read', true],
      [false, 'unreachable', undefined],
      [false, 'notOffered', undefined],
    ])
  })

  it('answers 404 as a node without the capability does, and for an org the account is not in', async () => {
    expect((await get(createMockNode(), '/api/orgs/acme/convergence')).status).toBe(404)
    expect((await get(createMockNode({ convergence: true }), '/api/orgs/other/convergence')).status).toBe(404)
  })

  it('is the owner’s: a hosted member is refused', async () => {
    expect((await get(createMockNode({ convergence: true, guest: { member: 'dave', label: 'Dave' } }), '/api/orgs/acme/convergence')).status).toBe(403)
  })
})
