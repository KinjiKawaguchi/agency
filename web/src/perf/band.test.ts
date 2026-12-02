import { isOverLimit } from './band'

describe('a chunk against its limit', () => {
  it('is over it by one byte, and not at it or under it', () => {
    expect(isOverLimit(100_001, 100_000)).toBe(true)
    expect(isOverLimit(100_000, 100_000)).toBe(false)
    expect(isOverLimit(99_999, 100_000)).toBe(false)
  })
})
