import type { Explanation } from '@/api/teamview'
import { explanationKey } from './explanationKey'

const base = (parts: unknown[], extra: Partial<Explanation> = {}): Explanation => ({ summary: 'Decide it.', background: { about: 'About.', whyNow: '', ifNobodyDecides: '' }, parts: parts as Explanation['parts'], ...extra })

describe('the key of an explanation', () => {
  it('is the same for the same explanation, and differs for one that was replaced', () => {
    expect(explanationKey(base([]))).toBe(explanationKey(base([])))
    expect(explanationKey(base([]))).not.toBe(explanationKey(base([{ type: 'source', text: 'New.' }])))
    expect(explanationKey(undefined)).not.toBe(explanationKey(base([])))
  })
})
