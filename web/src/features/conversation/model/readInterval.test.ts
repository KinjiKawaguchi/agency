import { AWAITING_MS, QUIET_MS, readInterval } from './readInterval'

describe('how soon a conversation is read again', () => {
  it('is soon while a reply is awaited, and less often when it is not', () => {
    expect(readInterval(true)).toBe(AWAITING_MS)
    expect(readInterval(false)).toBe(QUIET_MS)
    expect(AWAITING_MS).toBeLessThan(QUIET_MS)
  })

  it('is the quiet one until the first read has said whether a reply is awaited', () => {
    expect(readInterval(undefined)).toBe(QUIET_MS)
  })
})
