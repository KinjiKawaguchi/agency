import { isMeasuredEngine, isThreadApart, longestStall } from './thread'
import { PROBE_WAIT_MS } from './pageLimits'

// A page runs scripts only where its frame has a thread of its own and the engine is one whose behavior under the attempts is measured. The browser is asked, and a thread that stood still while the relay
// was busy is the same thread.

const busyFor = (ms: number): void => {
  const until = performance.now() + ms
  while (performance.now() < until) {
    // Busy on purpose.
  }
}

describe('the engines whose pages run', () => {
  it.each([
    ['Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36', true],
    ['Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) HeadlessChrome/131.0.0.0 Safari/537.36', false],
    ['Mozilla/5.0 (Macintosh; Intel Mac OS X 10.15; rv:132.0) Gecko/20100101 Firefox/132.0', false],
    ['Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Safari/605.1.15', false],
    ['Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) CriOS/131.0.0.0 Mobile/15E148 Safari/604.1', false],
    ['', false],
  ])('%s → %s', (userAgent, isMeasured) => {
    expect(isMeasuredEngine(userAgent)).toBe(isMeasured)
  })
})

describe('whether the relay is on a thread of its own', () => {
  afterEach(() => vi.useRealTimers())

  it('says it is when the relay answers and this thread kept turning meanwhile', async () => {
    // A machine that is busy with other work can stall this thread by itself for as long as the bound, and then the answer is no, which is the safe one: one quiet round among a few is enough here, and
    // the test of the same thread below and the one of a relay that never answers hold the other side.
    await vi.waitFor(async () => expect(await isThreadApart(() => new Promise<void>((resolve) => setTimeout(resolve, 150)))).toBe(true), { timeout: 15_000, interval: 50 })
  })

  it('says it is not when this thread stood still while the relay was busy: they are one thread', async () => {
    expect(
      await isThreadApart(
        () =>
          new Promise<void>((resolve) =>
            setTimeout(() => {
              busyFor(160)
              resolve()
            }, 30),
          ),
      ),
    ).toBe(false)
  })

  it('says it is not when the relay never answers, after the time it is waited for, and does not wait longer', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    let result: boolean | undefined
    void isThreadApart(() => new Promise<void>(() => undefined)).then((answer) => {
      result = answer
    })
    await vi.advanceTimersByTimeAsync(PROBE_WAIT_MS - 1)
    expect(result).toBeUndefined()
    await vi.advanceTimersByTimeAsync(2)
    await vi.waitFor(() => expect(result).toBe(false))
  })

  it('says it is not when asking fails', async () => {
    expect(await isThreadApart(() => Promise.reject(new Error('no relay')))).toBe(false)
  })

  it('measures the longest time between two turns of this thread while it waits', async () => {
    const stall = longestStall(new Promise<void>((resolve) => setTimeout(() => {
      busyFor(120)
      resolve()
    }, 20)))
    expect(await stall).toBeGreaterThanOrEqual(100)
  })
})
