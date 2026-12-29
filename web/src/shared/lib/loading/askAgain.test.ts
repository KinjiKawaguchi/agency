import { askAgain } from './askAgain'

const gone = () => Promise.reject(new Error('gone'))

describe('files that are asked for again by themselves', () => {
  beforeEach(() => vi.useFakeTimers())
  afterEach(() => vi.useRealTimers())

  it('are asked for once where they come', async () => {
    const load = vi.fn(() => Promise.resolve('files'))
    await expect(askAgain(load)).resolves.toBe('files')
    await vi.advanceTimersByTimeAsync(10_000)
    expect(load).toHaveBeenCalledTimes(1)
  })

  it('are asked for again after a wait, and the second wait is past a network that changes twice within about a second', async () => {
    const load = vi.fn<() => Promise<string>>().mockImplementationOnce(gone).mockImplementationOnce(gone).mockResolvedValue('files')
    const asked = askAgain(load)
    await vi.advanceTimersByTimeAsync(399)
    expect(load).toHaveBeenCalledTimes(1)
    await vi.advanceTimersByTimeAsync(1)
    expect(load).toHaveBeenCalledTimes(2)
    await vi.advanceTimersByTimeAsync(1399)
    expect(load).toHaveBeenCalledTimes(2)
    await vi.advanceTimersByTimeAsync(1)
    await expect(asked).resolves.toBe('files')
    expect(load).toHaveBeenCalledTimes(3)
  })

  it('are given up after the third try', async () => {
    const load = vi.fn(gone)
    const asked = expect(askAgain(load)).rejects.toThrow('gone')
    await vi.advanceTimersByTimeAsync(60_000)
    await asked
    expect(load).toHaveBeenCalledTimes(3)
  })

  it('are not asked for again once nobody wants them', async () => {
    const load = vi.fn(gone)
    let isWanted = true
    const asked = expect(askAgain(load, () => isWanted)).rejects.toThrow('gone')
    await vi.advanceTimersByTimeAsync(100)
    isWanted = false
    await vi.advanceTimersByTimeAsync(60_000)
    await asked
    expect(load).toHaveBeenCalledTimes(1)
  })
})
