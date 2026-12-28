// @vitest-environment jsdom
import { whenIdle } from './whenIdle'

// The browser's frames and its idle time come when the test says so.
let frames: Map<number, () => void>
let idles: Map<number, () => void>
let options: unknown[]

const queueOf = (queue: () => Map<number, () => void>) => (work: () => void, given?: unknown) => {
  if (given !== undefined) options.push(given)
  const id = queue().size + 1
  queue().set(id, work)
  return id
}
const run = (queue: Map<number, () => void>) => [...queue.values()].forEach((work) => work())

beforeEach(() => {
  frames = new Map()
  idles = new Map()
  options = []
  vi.stubGlobal('requestAnimationFrame', (work: () => void) => queueOf(() => frames)(work))
  vi.stubGlobal('cancelAnimationFrame', (id: number) => frames.delete(id))
  vi.stubGlobal('requestIdleCallback', queueOf(() => idles))
  vi.stubGlobal('cancelIdleCallback', (id: number) => idles.delete(id))
})
afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

describe('work for when the browser is idle', () => {
  it('waits for the frame and then for the idle time, which a busy browser puts off by 200 ms at the most', () => {
    const work = vi.fn()
    whenIdle(work)
    expect(idles.size).toBe(0)
    run(frames)
    expect(work).not.toHaveBeenCalled()
    expect(options).toEqual([{ timeout: 200 }])
    run(idles)
    expect(work).toHaveBeenCalledOnce()
  })

  it('is called off before the frame, and after it', () => {
    const work = vi.fn()
    whenIdle(work)()
    expect(frames.size).toBe(0)
    const callOff = whenIdle(work)
    run(frames)
    expect(idles.size).toBe(1)
    callOff()
    expect(idles.size).toBe(0)
    expect(work).not.toHaveBeenCalled()
  })

  it('is done after the frame in a browser that does not tell its idle time, and is called off there too', () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    vi.stubGlobal('requestIdleCallback', undefined)
    const work = vi.fn()
    whenIdle(work)
    run(frames)
    expect(work).not.toHaveBeenCalled()
    vi.runAllTimers()
    expect(work).toHaveBeenCalledOnce()

    frames.clear()
    const callOff = whenIdle(work)
    run(frames)
    callOff()
    vi.runAllTimers()
    expect(work).toHaveBeenCalledOnce()
  })
})
