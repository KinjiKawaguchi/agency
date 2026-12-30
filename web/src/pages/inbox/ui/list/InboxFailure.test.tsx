import { screen, waitFor } from '@testing-library/react'
import { createApiClient } from '@/api/client'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmInbox } from '@/test/warmPages'

beforeAll(() => warmInbox())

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

/** The waits of the page (1, 2, 4, 8 and 15 seconds) at a tenth of their length: a failure said at 7 seconds is said at 700 ms here. */
const TENTH = [100, 200, 400, 800, 1500]

const wait = (ms: number): Promise<void> => new Promise((resolve) => setTimeout(resolve, ms))

describe('the inbox while its requests cannot be read yet', () => {
  it('says so once the reads have failed for about 7 seconds (the fourth try), not before, goes on trying, and is the list as soon as a try answers', async () => {
    const { node, client, reads } = failingFirst(5)
    renderApp({ path: '/desk', node, client, enrolled: true, retryDelays: TENTH })
    await waitFor(() => expect(reads.size).toBeGreaterThan(0))
    // At 500 ms (5 seconds) three tries have failed: it is still the skeleton.
    await wait(500)
    expect(screen.queryByText('Requests could not be read')).not.toBeInTheDocument()
    expect(await screen.findByText('Requests could not be read', { selector: '.framed-notice strong' }, { timeout: 2000 })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Read again' })).toBeInTheDocument()
    // It was said while the tries went on: the fifth read has not been made.
    expect(Math.max(...reads.values())).toBeLessThanOrEqual(4)
    expect(await screen.findByRole('option', { name: new RegExp(PROPOSAL) }, { timeout: 6000 })).toBeInTheDocument()
    await waitFor(() => expect(screen.queryByText('Requests could not be read')).not.toBeInTheDocument())
  })

  it('shows the skeleton, not the failure, while the first three tries have failed and the fourth answers', async () => {
    const { node, client, reads } = failingFirst(3)
    renderApp({ path: '/desk', node, client, enrolled: true, retryDelays: TENTH })
    await waitFor(() => expect(reads.size).toBeGreaterThan(0))
    await wait(500)
    expect(screen.queryByText('Requests could not be read')).not.toBeInTheDocument()
    expect(screen.queryByRole('option', { name: new RegExp(PROPOSAL) })).not.toBeInTheDocument()
    expect(await screen.findByRole('option', { name: new RegExp(PROPOSAL) }, { timeout: 4000 })).toBeInTheDocument()
    expect(screen.queryByText('Requests could not be read')).not.toBeInTheDocument()
  })

  it('says it too, at the same time, when the viewer’s own read is the one that fails, and is the list once it answers', async () => {
    const node = createTestNode()
    let reads = 0
    const client = createApiClient(async (request) => {
      if (new URL(request.url, 'http://mock.local').pathname === '/api/me' && (reads += 1) <= 5) return new Response(JSON.stringify({ error: 'The node is starting.' }), { status: 503, headers: { 'content-type': 'application/json' } })
      return node.handle(request)
    })
    renderApp({ path: '/desk', node, client, enrolled: true, retryDelays: TENTH })
    await waitFor(() => expect(reads).toBeGreaterThan(0))
    await wait(500)
    expect(screen.queryByText('Requests could not be read')).not.toBeInTheDocument()
    expect(await screen.findByText('Requests could not be read', {}, { timeout: 2000 })).toBeInTheDocument()
    expect(reads).toBeLessThanOrEqual(4)
    expect(await screen.findByRole('option', { name: new RegExp(PROPOSAL) }, { timeout: 6000 })).toBeInTheDocument()
  })
})
