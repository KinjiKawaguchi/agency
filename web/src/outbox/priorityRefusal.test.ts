import { refusalOf } from './priorityRefusal'

describe('which refusal of a priority the page has words for', () => {
  it.each([
    [404, 'not found', 'harness'],
    [403, 'only the owner of this team sets a priority', 'owner'],
    [400, 'a newer decision for this item was already applied', 'newer'],
  ])('tells %s as %s', (status, reason, refusal) => {
    expect(refusalOf(status, reason)).toBe(refusal)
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
