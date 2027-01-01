import { lastIn, nextAfter, openIn, queueOf, skipIn, type Queue } from './queue'

const all = () => true
const but = (...gone: string[]) => (key: string) => !gone.includes(key)

describe('the requests gone through one after another', () => {
  it('begin at the first', () => {
    expect(openIn(queueOf(['a', 'b', 'c']), all)).toBe('a')
    expect(openIn(queueOf([]), all)).toBeUndefined()
  })

  it('go on to the next that waits once the open one does not, and come round to one that was passed', () => {
    const queue = { order: ['a', 'b', 'c'], at: 'b' }
    expect(openIn(queue, but('b'))).toBe('c')
    expect(openIn(queue, but('b', 'c'))).toBe('a')
    expect(openIn(queue, but('a', 'b', 'c'))).toBeUndefined()
  })

  it('never name the open one as the next', () => {
    expect(nextAfter(['a'], 'a', all)).toBeUndefined()
    expect(nextAfter(['a', 'b'], 'a', but('b'))).toBeUndefined()
    expect(nextAfter(['a', 'b'], 'b', all)).toBe('a')
  })

  it('leave a skipped one for last', () => {
    const queue = skipIn(queueOf(['a', 'b', 'c']), all)
    expect(queue).toEqual({ order: ['b', 'c', 'a'], at: 'b' })
    expect(skipIn(skipIn(queue, all), all)).toEqual({ order: ['a', 'b', 'c'], at: 'a' })
  })

  it('take one that comes back as the last, so that leaving the others for last reaches it, and stay at the open one', () => {
    const queue = lastIn({ order: ['a', 'b', 'c'], at: 'b' }, 'a')
    expect(queue).toEqual({ order: ['b', 'c', 'a'], at: 'b' })
    expect(skipIn(skipIn(queue, all), all).at).toBe('a')
  })

  /** The ones that leaving each for last opens, one after another, until as many were open as wait. */
  const opened = (queue: Queue, isWaiting: (key: string) => boolean, count: number): (string | undefined)[] =>
    Array.from({ length: count }).reduce<{ queue: Queue; seen: (string | undefined)[] }>(({ queue: now, seen }) => ({ queue: skipIn(now, isWaiting), seen: [...seen, openIn(now, isWaiting)] }), { queue, seen: [] }).seen

  it('come up once each before one comes up again, wherever the run stands and whichever of them wait', () => {
    const keys = ['a', 'b', 'c', 'd']
    for (const at of keys) {
      for (let gone = 0; gone < 2 ** keys.length; gone += 1) {
        const waiting = keys.filter((_, place) => (gone & (1 << place)) === 0)
        const seen = opened({ order: keys, at }, (key) => waiting.includes(key), waiting.length)
        expect(seen.toSorted()).toEqual(waiting)
      }
    }
  })

  it('reach one that comes back before the open one, and one that was taken back', () => {
    // The answer to `a` did not go out while `b` is open.
    expect(opened({ order: ['a', 'b', 'c'], at: 'b' }, all, 4)).toEqual(['b', 'a', 'c', 'b'])
    // `b` was put off after `a` was left for last, and comes back as the last.
    expect(opened(lastIn(skipIn(queueOf(['a', 'b', 'c']), all), 'b'), all, 3)).toEqual(['b', 'c', 'a'])
    // `a` was taken back while `c` was open: it is opened where it stands.
    expect(opened({ order: ['a', 'b', 'c'], at: 'a' }, all, 4)).toEqual(['a', 'b', 'c', 'a'])
  })

  it('stay as they are where nothing else waits', () => {
    const queue = queueOf(['a', 'b'])
    expect(skipIn(queue, but('b'))).toBe(queue)
    expect(skipIn(queue, but('a', 'b'))).toBe(queue)
  })
})
