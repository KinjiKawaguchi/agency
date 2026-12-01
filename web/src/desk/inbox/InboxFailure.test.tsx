import { screen, waitFor } from '@testing-library/react'
import { createApiClient } from '../../api/client'
import { renderApp } from '../../test/render'
import { createTestNode } from '../../test/testDevice'

const PROPOSAL = 'Add a second frontend agent'

/** A node whose teams answer 503 (not ready) for their first `failures` reads, and then answer. */
function failingFirst(failures: number) {
  const node = createTestNode()
  const reads = new Map<string, number>()
  const client = createApiClient(async (request) => {
    const path = new URL(request.url, 'http://mock.local').pathname
    if (/\/teams\/[^/]+\/view$/.test(path)) {
      const done = reads.get(path) ?? 0
      reads.set(path, done + 1)
      if (done < failures) return new Response(JSON.stringify({ error: 'The team is not ready.' }), { status: 503, headers: { 'content-type': 'application/json' } })
    }
    return node.handle(request)
  })
  return { node, client, reads }
}

describe('the inbox while its requests cannot be read yet', () => {
  it('says so once the first retry has failed, goes on trying, and is the list as soon as a retry answers', async () => {
    const { node, client, reads } = failingFirst(4)
    renderApp({ path: '/desk', node, client, enrolled: true, retryDelays: [40, 40, 40, 40, 40] })
    expect(await screen.findByText('Requests could not be read')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Read again' })).toBeInTheDocument()
    // The failure was said while the reads were still being tried: they have not all failed for good.
    expect([...reads.values()].every((count) => count <= 4)).toBe(true)
    expect(await screen.findByRole('option', { name: new RegExp(PROPOSAL) }, { timeout: 4000 })).toBeInTheDocument()
    await waitFor(() => expect(screen.queryByText('Requests could not be read')).not.toBeInTheDocument())
  })

  it('shows the skeleton, not the failure, while only the first read has failed', async () => {
    const { node, client, reads } = failingFirst(1)
    renderApp({ path: '/desk', node, client, enrolled: true, retryDelays: [600, 600, 600, 600, 600] })
    await waitFor(() => expect(reads.size).toBeGreaterThan(0))
    await new Promise((resolve) => setTimeout(resolve, 250))
    expect(screen.queryByText('Requests could not be read')).not.toBeInTheDocument()
    expect(screen.queryByRole('option', { name: new RegExp(PROPOSAL) })).not.toBeInTheDocument()
    expect(await screen.findByRole('option', { name: new RegExp(PROPOSAL) }, { timeout: 4000 })).toBeInTheDocument()
  })

  it('says it as soon as the first retry has failed, not after more of them', async () => {
    const { node, client, reads } = failingFirst(5)
    renderApp({ path: '/desk', node, client, enrolled: true, retryDelays: [500, 500, 500, 500, 500] })
    expect(await screen.findByText('Requests could not be read', {}, { timeout: 3000 })).toBeInTheDocument()
    expect(Math.max(...reads.values())).toBeLessThanOrEqual(2)
  })

  it('says it too when the viewer’s own read is the one that fails, and is the list once it answers', async () => {
    const node = createTestNode()
    let reads = 0
    const client = createApiClient(async (request) => {
      if (new URL(request.url, 'http://mock.local').pathname === '/api/me' && (reads += 1) <= 3) return new Response(JSON.stringify({ error: 'The node is starting.' }), { status: 503, headers: { 'content-type': 'application/json' } })
      return node.handle(request)
    })
    renderApp({ path: '/desk', node, client, enrolled: true, retryDelays: [300, 300, 300, 300, 300] })
    expect(await screen.findByText('Requests could not be read', {}, { timeout: 3000 })).toBeInTheDocument()
    expect(reads).toBeLessThanOrEqual(2)
    expect(await screen.findByRole('option', { name: new RegExp(PROPOSAL) }, { timeout: 4000 })).toBeInTheDocument()
  })
})
