import { describe, expect, it } from 'vitest'
import { scopedOrgs } from './orgScope'

describe('scopedOrgs', () => {
  const readable = ['lab', 'shop', 'farm']

  it('shows every readable org when none is chosen', () => {
    expect(scopedOrgs(readable, [])).toEqual(readable)
  })

  it('shows the chosen orgs the screen can read, in the screen order', () => {
    expect(scopedOrgs(readable, ['farm', 'lab'])).toEqual(['lab', 'farm'])
  })

  it('shows every readable org when none of the chosen ones is readable here', () => {
    expect(scopedOrgs(readable, ['bank'])).toEqual(readable)
  })

  it('shows only the org the address names while it is readable', () => {
    expect(scopedOrgs(readable, ['lab'], 'shop')).toEqual(['shop'])
  })

  it('ignores an address org the screen cannot read', () => {
    expect(scopedOrgs(readable, ['lab'], 'bank')).toEqual(['lab'])
  })
})
