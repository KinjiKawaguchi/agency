import { convergenceAt } from '../../mock/features/convergence'
import { ApiError } from '../errors'
import { at } from '../routes'
import { convergenceCalls } from './convergence'
import type { Transport } from './transport'

// The org's convergence is read from the node by the org's own address, and what comes back goes through its reader: a malformed answer is the node's failure, never a value on screen.

const sample = convergenceAt('acme', new Date('2026-12-07T12:00:00Z'))

function transportAnswering(answer: unknown): { transport: Transport; asked: Array<{ route: string; path: string }> } {
  const asked: Array<{ route: string; path: string }> = []
  const refuse = () => Promise.reject(new Error('not sent'))
  const transport: Transport = {
    get: <T,>(target: { route: string; path: string }) => (asked.push({ route: target.route, path: target.path }), Promise.resolve(answer as T)),
    post: refuse,
    put: refuse,
    remove: refuse,
  }
  return { transport, asked }
}

describe('the call that gives an org’s convergence', () => {
  it('reads the org’s convergence at the org’s address and gives the answer as the reader reads it', async () => {
    const { transport, asked } = transportAnswering(sample)
    expect(await convergenceCalls(transport).orgConvergence('acme')).toEqual(sample)
    expect(asked).toEqual([at('GET /api/orgs/{org}/convergence', { org: 'acme' })])
  })

  it('rejects a malformed answer as the node’s failure', async () => {
    const { transport } = transportAnswering({ org: 'acme', nodes: [] })
    await expect(convergenceCalls(transport).orgConvergence('acme')).rejects.toBeInstanceOf(ApiError)
    await expect(convergenceCalls(transport).orgConvergence('acme')).rejects.toMatchObject({ status: 503 })
  })
})
