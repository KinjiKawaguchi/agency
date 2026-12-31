import type { Sample } from '../../api/samples'
import { createSampleQueue, MAX_SAMPLES_PER_REPORT } from './samples'

const sample = (n: number): Sample => ({ route: 'GET /api/me', status: '2xx', ms: n })

describe('the samples that wait for the next report', () => {
  it('are taken oldest first, and taking leaves none', () => {
    const queue = createSampleQueue()
    queue.add(sample(1))
    queue.add(sample(2))
    expect(queue.size()).toBe(2)
    expect(queue.take().map((one) => one.ms)).toEqual([1, 2])
    expect(queue.size()).toBe(0)
    expect(queue.take()).toEqual([])
  })

  it('keep the newest 200 and drop the older, which are never a second request', () => {
    const queue = createSampleQueue()
    for (let n = 1; n <= MAX_SAMPLES_PER_REPORT + 5; n++) queue.add(sample(n))
    const taken = queue.take()
    expect(taken).toHaveLength(MAX_SAMPLES_PER_REPORT)
    expect(taken[0]?.ms).toBe(6)
    expect(taken[taken.length - 1]?.ms).toBe(MAX_SAMPLES_PER_REPORT + 5)
  })

  it('can be cleared, and do not change a list that was taken', () => {
    const queue = createSampleQueue()
    queue.add(sample(1))
    const taken = queue.take()
    queue.add(sample(2))
    expect(taken.map((one) => one.ms)).toEqual([1])
    queue.clear()
    expect(queue.size()).toBe(0)
  })
})
