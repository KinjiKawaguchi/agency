// @vitest-environment jsdom
import { focusManager, QueryObserver } from '@tanstack/react-query'
import { ApiError, type ApiClient } from './client'
import { POLL_MS, teamQuery } from './queries'
import { createQueryClient } from '../app/queryClient'

// A page, so that the poll's timer runs (the query library sets no timer where there is no window).

/** How many times the team is read over two polls, when every read answers `status`. */
async function readsOverTwoPolls(status: number): Promise<number> {
  let calls = 0
  const api = {
    teamSnapshot: () => {
      calls += 1
      return Promise.reject(new ApiError('no such team', status))
    },
  } as unknown as ApiClient
  const observer = new QueryObserver(createQueryClient([]), teamQuery(api, 'acme', 'app'))
  const stop = observer.subscribe(() => undefined)
  await vi.advanceTimersByTimeAsync(2 * POLL_MS + 1_000)
  stop()
  return calls
}

describe('the poll of a team that could not be read', () => {
  beforeEach(() => {
    vi.useFakeTimers()
    // The poll reads only while the page is in front.
    focusManager.setFocused(true)
  })
  afterEach(() => {
    focusManager.setFocused(undefined)
    vi.useRealTimers()
  })

  it('reads at each poll a team whose node could not answer', async () => {
    expect(await readsOverTwoPolls(503)).toBe(3)
  })

  it('reads once a team the node said is not there', async () => {
    expect(await readsOverTwoPolls(404)).toBe(1)
  })
})
