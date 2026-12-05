import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { ENVELOPE_MAX_AGE_SECONDS, isPastMaxAge } from './expiry'

const MADE = '2026-11-24T12:00:00Z'
const madeMs = Date.parse(MADE)

describe('the age after which a signed decision is not sent', () => {
  it('is the protocol’s: the constant of agency-proto the receiving node refuses by, and the 7 days the protocol document names', () => {
    const rust = readFileSync(join(process.cwd(), '../crates/agency-proto/src/envelope.rs'), 'utf8')
    const written = /pub const MAX_AGE_SECONDS: i64 = ([\d* ]+);/.exec(rust)?.[1]
    expect(written, 'the constant is not where it was').toBeDefined()
    // The constant is written as a product of whole numbers (7 * 24 * 60 * 60).
    const product = (written as string).split('*').reduce((all, factor) => all * Number(factor.trim()), 1)
    expect(ENVELOPE_MAX_AGE_SECONDS).toBe(product)
    const protocol = readFileSync(join(process.cwd(), '../docs/protocol.md'), 'utf8')
    expect(protocol).toContain('expiry (7 days after it was made')
    expect(ENVELOPE_MAX_AGE_SECONDS).toBe(7 * 24 * 3600)
  })

  it('is passed after a whole second more than the limit, as the node counts it, and not at the limit', () => {
    const limitMs = madeMs + ENVELOPE_MAX_AGE_SECONDS * 1000
    expect(isPastMaxAge(MADE, limitMs)).toBe(false)
    expect(isPastMaxAge(MADE, limitMs + 999)).toBe(false)
    expect(isPastMaxAge(MADE, limitMs + 1000)).toBe(true)
    expect(isPastMaxAge(MADE, madeMs)).toBe(false)
  })

  it('does not take a decision for old when its time is ahead of this device’s clock, or cannot be read: the node decides', () => {
    expect(isPastMaxAge(MADE, madeMs - 3_600_000)).toBe(false)
    for (const unreadable of ['', 'yesterday', '2026-02-30T00:00:00Z', '2026-11-24 12:00:00', '2026-11-24T12:00:00+09:00']) expect(isPastMaxAge(unreadable, madeMs + 30 * 86_400_000), unreadable).toBe(false)
  })
})
