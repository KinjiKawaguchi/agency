import { refusalOf } from './priorityRefusal'

describe('which refusal of a priority the page has words for', () => {
  it.each([
    [404, 'not found', 'harness'],
    [403, 'only the owner of this team sets a priority', 'owner'],
    [400, 'a newer decision for this item was already applied', 'newer'],
  ])('tells %s as %s', (status, reason, refusal) => {
    expect(refusalOf(status, reason)).toBe(refusal)
  })

  it('goes by the code when the node gives one, and by its words only when it gives none', () => {
    expect(refusalOf(400, 'a priority made before the last one', 'newerDecisionApplied')).toBe('newer')
    expect(refusalOf(400, 'a newer decision for this item was already applied', 'invalid')).toBeUndefined()
    expect(refusalOf(409, 'x', 'newerDecisionApplied')).toBeUndefined()
    expect(refusalOf(403, 'x', 'newerDecisionApplied')).toBe('owner')
    expect(refusalOf(404, 'x', 'invalid')).toBe('harness')
  })

  it.each([
    [400, 'the team’s node runs release 0.2.0, which does not have a ticket’s priority being set; it needs an update'],
    [400, 'malformed priority'],
    [400, undefined],
    [409, 'a newer decision for this item was already applied'],
    [500, 'busy'],
    [undefined, 'a newer decision for this item was already applied'],
  ])('leaves %s with %s to the node’s own words', (status, reason) => {
    expect(refusalOf(status, reason)).toBeUndefined()
  })
})
