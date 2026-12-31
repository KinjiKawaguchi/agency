import { act, render, screen } from '@testing-library/react'
import type { ComponentType } from 'react'
import { POLL_MS } from '../api/queries'
import { onDemand } from '../shared/lib/loading'
import { LateNotices } from './LateNotices'

// The files are stood in for: a real import takes its own time, which the stopped clock of these tests does not pass. That the frame brings the real ones is in Notices.test.tsx, and that
// a browser asks for them again in e2e/notices-again.spec.ts.
const Said = () => <p>the notices are here</p>
const gone = () => Promise.reject(new Error('the notices did not arrive'))

/** Past the tries that one asking makes by itself, and how many they are (askAgain.test.ts). */
const ONE_ASKING_MS = 2_000
const TRIES = 3
const pass = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms))

describe('the notices, whose files come after the frame', () => {
  beforeEach(() => vi.useFakeTimers())
  afterEach(() => vi.useRealTimers())

  it('are asked for again as often as the node is read, until they are here, and not after that', async () => {
    const load = vi.fn<() => Promise<ComponentType>>(gone)
    const { container } = render(<LateNotices source={onDemand(load)} />)
    await pass(ONE_ASKING_MS)
    expect(load).toHaveBeenCalledTimes(TRIES)
    // Between two askings nothing is asked for, and the page shows nothing of it.
    await pass(POLL_MS - ONE_ASKING_MS - 1)
    expect(load).toHaveBeenCalledTimes(TRIES)
    expect(container).toBeEmptyDOMElement()
    await pass(1 + ONE_ASKING_MS)
    expect(load).toHaveBeenCalledTimes(2 * TRIES)
    load.mockResolvedValue(Said)
    await pass(POLL_MS)
    expect(screen.getByText('the notices are here')).toBeInTheDocument()
    expect(load).toHaveBeenCalledTimes(2 * TRIES + 1)
    // No timer is left that would go on for nothing.
    expect(vi.getTimerCount()).toBe(0)
  })

  it('are not asked for any more once the frame is gone', async () => {
    const load = vi.fn<() => Promise<ComponentType>>(gone)
    const { unmount } = render(<LateNotices source={onDemand(load)} />)
    await pass(ONE_ASKING_MS)
    unmount()
    await pass(3 * POLL_MS)
    expect(load).toHaveBeenCalledTimes(TRIES)
  })

  it('are there from the first draw of a later frame', async () => {
    const source = onDemand<ComponentType>(() => Promise.resolve(Said))
    await source.load()
    render(<LateNotices source={source} />)
    expect(screen.getByText('the notices are here')).toBeInTheDocument()
  })
})
