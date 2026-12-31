import { lastIn, nextAfter, openIn, queueOf, skipIn } from './queue'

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

  it('stay as they are where nothing else waits', () => {
    const queue = queueOf(['a', 'b'])
    expect(skipIn(queue, but('b'))).toBe(queue)
    expect(skipIn(queue, but('a', 'b'))).toBe(queue)
  })
})
