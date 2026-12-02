import { en } from '../i18n/en'
import { nextTryIn } from './nextTry'

const NOW = Date.parse('2026-12-01T12:00:00Z')
const at = (plusMs: number): { nextAt: string } => ({ nextAt: new Date(NOW + plusMs).toISOString() })
const relative = (when: string): string => `relative ${when}`

describe('when a kept entry is tried next', () => {
  it('is nothing when there is no next try, or it is due now or past', () => {
    expect(nextTryIn({}, en, relative, NOW)).toBeNull()
    expect(nextTryIn(at(0), en, relative, NOW)).toBeNull()
    expect(nextTryIn(at(-1_000), en, relative, NOW)).toBeNull()
  })

  it('is "under a minute" up to one minute away, and the time the formatter gives from one minute on', () => {
    expect(nextTryIn(at(1), en, relative, NOW)).toBe(en.desk.recent.underMinute)
    expect(nextTryIn(at(59_999), en, relative, NOW)).toBe(en.desk.recent.underMinute)
    expect(nextTryIn(at(60_000), en, relative, NOW)).toBe(`relative ${at(60_000).nextAt}`)
    expect(nextTryIn(at(300_000), en, relative, NOW)).toBe(`relative ${at(300_000).nextAt}`)
  })
})
