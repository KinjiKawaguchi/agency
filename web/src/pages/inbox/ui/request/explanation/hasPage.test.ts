import fc from 'fast-check'
import type { Explanation } from '@/api/teamview'
import { hasPageIn } from './hasPage'
import { modelOf } from '@/entities/explanation'

describe('whether a request is laid out around its page', () => {
  it('is what the explanation’s reader says of its page, for any page member', () => {
    const member = fc.oneof(fc.constant(undefined), fc.constant(null), fc.string(), fc.integer(), fc.array(fc.string()), fc.record({ html: fc.oneof(fc.string(), fc.integer()), fallback: fc.oneof(fc.string(), fc.constantFrom('', '   ', '\n', 'Words.'), fc.integer()) }, { requiredKeys: [] }))
    fc.assert(
      fc.property(member, (page) => {
        const explanation = { summary: 'S.', background: { about: '', whyNow: '', ifNobodyDecides: '' }, parts: [], page } as unknown as Explanation
        expect(hasPageIn(explanation)).toBe(modelOf(explanation)?.page !== undefined)
      }),
    )
    expect(hasPageIn(undefined)).toBe(false)
  })
})
