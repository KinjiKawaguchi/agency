import { act, render, screen } from '@testing-library/react'
import { POLL_MS } from '../api/queries'
import { LateNotices } from './LateNotices'

// The files are asked for through the getter: each look at it is one try.
const arrival = vi.hoisted(() => ({ fails: true, tries: 0 }))
vi.mock('./Notices', () => ({
  get Notices() {
    arrival.tries += 1
    if (arrival.fails) throw new Error('the notices did not arrive')
    return () => <p>the notices are here</p>
  },
}))

/** Past the tries that one asking makes by itself (askAgain.test.ts). */
const ONE_ASKING_MS = 2_000
const pass = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms))
/** How many tries were made while `ms` passed. */
async function triesIn(ms: number): Promise<number> {
  const before = arrival.tries
  await pass(ms)
  return arrival.tries - before
}

// Files that came once stay for the life of the page, so the tests in which they do not come are first.
describe('the notices, whose files come after the frame', () => {
  beforeEach(() => vi.useFakeTimers())
  afterEach(() => vi.useRealTimers())

  it('are not asked for any more once the frame is gone', async () => {
    const { unmount } = render(<LateNotices />)
    expect(await triesIn(ONE_ASKING_MS)).toBeGreaterThan(0)
    unmount()
    expect(await triesIn(3 * POLL_MS)).toBe(0)
  })

  it('are asked for again as often as the node is read, until they are here, and not after that', async () => {
    const { container } = render(<LateNotices />)
    expect(await triesIn(ONE_ASKING_MS)).toBeGreaterThan(0)
    // Between two askings nothing is asked for, and the page shows nothing of it.
    expect(await triesIn(POLL_MS - ONE_ASKING_MS - 1)).toBe(0)
    expect(container).toBeEmptyDOMElement()
    expect(await triesIn(ONE_ASKING_MS)).toBeGreaterThan(0)
    expect(await triesIn(POLL_MS)).toBeGreaterThan(0)
    arrival.fails = false
    await pass(POLL_MS)
    expect(screen.getByText('the notices are here')).toBeInTheDocument()
    expect(await triesIn(3 * POLL_MS)).toBe(0)
    // No timer is left that would go on for nothing.
    expect(vi.getTimerCount()).toBe(0)
  })

  it('are there from the first draw of a later frame', () => {
    render(<LateNotices />)
    expect(screen.getByText('the notices are here')).toBeInTheDocument()
  })
})
