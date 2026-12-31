import { MalformedAnswer } from './malformedAnswer'
import { readClaimLinkStatus } from './seatClaimsAnswers'

describe('reading one seat’s invitation', () => {
  const until = '2026-12-28T10:00:00.234567Z'
  it.each([{ state: 'none' }, { state: 'waiting', until }, { state: 'used', until }, { state: 'ended' }, { state: 'ended', until }])('keeps the state and only its own deadline', (answer) => {
    expect(readClaimLinkStatus(answer)).toEqual(answer)
  })

  it.each([
    null, [], {}, { state: 'unknown' }, { state: 'none', until }, { state: 'waiting' }, { state: 'used' }, { state: 'ended', until: null },
    { state: 'waiting', until: '2026-02-31T10:00:00Z' }, { state: 'used', until: '2026-12-28' }, { state: 'ended', until: 'unreadable' },
    { state: 'none', email: '' }, { state: 'waiting', until, link: '' }, { state: 'used', until, code: '' },
  ])('refuses an ambiguous answer before it enters a query', (answer) => {
    expect(() => readClaimLinkStatus(answer)).toThrow(MalformedAnswer)
  })
})
