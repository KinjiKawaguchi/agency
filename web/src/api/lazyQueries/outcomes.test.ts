import { focusManager, onlineManager, QueryClient, QueryObserver } from '@tanstack/react-query'
import { ApiError, type ApiClient } from '../client'
import { POLL_MS } from '../queries'
import { outcomesQuery } from './outcomes'

// A read that the node refused (403, 404) is the same at every read: coming back to the window, or the connection returning, does not ask the owner's numbers of the node again. A read that
// failed in another way is asked again, and so is one that has gone stale.
const answer = { org: 'acme', days: 90, from: '2026-09-01', until: '2026-11-30', generatedAt: '2026-11-30T00:00:00Z', series: [] }

/** A node that answers each read with the next of `answers` (an error is thrown), and counts the reads. */
function node(...answers: Array<Error | typeof answer>) {
  const reads = vi.fn(() => {
    const next = answers[Math.min(reads.mock.calls.length - 1, answers.length - 1)]
    return next instanceof Error ? Promise.reject(next) : Promise.resolve(next as typeof answer)
  })
  return { api: { calls: () => ({ outcomes: reads }) } as unknown as ApiClient, reads }
}

async function open(api: ApiClient) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  // The provider of a screen mounts the client, which is what listens for the window and the connection.
  client.mount()
  const observer = new QueryObserver(client, outcomesQuery(api, 'acme', 90))
  const unsubscribe = observer.subscribe(() => undefined)
  const stop = () => {
    unsubscribe()
    client.unmount()
  }
  await vi.waitFor(() => expect(observer.getCurrentResult().isFetching).toBe(false))
  return { observer, stop }
}

const comeBack = async () => {
  focusManager.setFocused(false)
  focusManager.setFocused(true)
  await Promise.resolve()
}
const reconnect = async () => {
  onlineManager.setOnline(false)
  onlineManager.setOnline(true)
  await Promise.resolve()
}

afterEach(() => {
  focusManager.setFocused(undefined)
  onlineManager.setOnline(true)
  vi.useRealTimers()
})

describe('the outcomes read', () => {
  it.each([403, 404])('is not asked again when the window comes back or the connection returns, after the node answered %s', async (status) => {
    const { api, reads } = node(new ApiError('Not for you.', status))
    const { stop } = await open(api)
    expect(reads).toHaveBeenCalledTimes(1)
    await comeBack()
    await reconnect()
    await new Promise((resolve) => setTimeout(resolve, 20))
    expect(reads).toHaveBeenCalledTimes(1)
    stop()
  })

  it.each([500, 503])('is asked again when the window comes back, after a %s, which is no refusal', async (status) => {
    const { api, reads } = node(new ApiError('The node is down.', status), answer)
    const { stop } = await open(api)
    expect(reads).toHaveBeenCalledTimes(1)
    await comeBack()
    await vi.waitFor(() => expect(reads).toHaveBeenCalledTimes(2))
    stop()
  })

  it('is asked again when the connection returns, after a read that did not reach the node', async () => {
    const { api, reads } = node(new TypeError('Failed to fetch'), answer)
    const { stop } = await open(api)
    await reconnect()
    await vi.waitFor(() => expect(reads).toHaveBeenCalledTimes(2))
    stop()
  })

  it('is asked again when the window comes back after the numbers have gone stale, and not before', async () => {
    vi.useFakeTimers({ toFake: ['Date'] })
    const { api, reads } = node(answer, answer)
    const { stop } = await open(api)
    await comeBack()
    expect(reads).toHaveBeenCalledTimes(1)
    vi.setSystemTime(Date.now() + 2 * POLL_MS + 1)
    await comeBack()
    await vi.waitFor(() => expect(reads).toHaveBeenCalledTimes(2))
    stop()
  })
})
