import { statusOf, wholeMs } from './samples'

describe('the class of an answer', () => {
  it('is its hundred, and nothing for a status that is not an answer of the node', () => {
    expect([200, 204, 299].map(statusOf)).toEqual(['2xx', '2xx', '2xx'])
    expect([300, 399].map(statusOf)).toEqual(['3xx', '3xx'])
    expect([400, 404, 499].map(statusOf)).toEqual(['4xx', '4xx', '4xx'])
    expect([500, 503, 599].map(statusOf)).toEqual(['5xx', '5xx', '5xx'])
    expect([0, 100, 199, 600, -1].map(statusOf)).toEqual([undefined, undefined, undefined, undefined, undefined])
  })
})

describe('the milliseconds a call took', () => {
  it('are whole, never negative, and no more than the node tells apart', () => {
    expect([0, 0.4, 0.5, 12.49, 12.5].map(wholeMs)).toEqual([0, 0, 1, 12, 13])
    expect(wholeMs(-3)).toBe(0)
    expect(wholeMs(30_000)).toBe(30_000)
    expect(wholeMs(90_000)).toBe(30_001)
  })
})
