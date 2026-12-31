import type { Me } from '../api/clientApi'
import { cancelCommandOf } from './recoveries'
import { commandOf, dayMade, finishCommandOf, keysOfRootOrgs } from './recoveryKeys'

const org = (id: string, isRoot: boolean, recoveryKey?: unknown) => ({ id, label: id.toUpperCase(), isRoot, teams: [], ...(recoveryKey === undefined ? {} : { recoveryKey }) })
const meOf = (...orgs: ReturnType<typeof org>[]): Me => ({ account: { id: 'alice', label: 'Alice', fingerprint: 'a1b2c3d4e5f6' }, orgs, funding: [] }) as Me

describe('the recovery keys of the orgs this node holds the root key of', () => {
  it('lists only the orgs whose root key the node holds', () => {
    expect(keysOfRootOrgs(meOf(org('a', true, { isSet: true }), org('b', false, { isSet: true }))).map((key) => key.org.id)).toEqual(['a'])
  })

  it('reads a key as made, with the time the node gave, and a missing one as not made', () => {
    expect(keysOfRootOrgs(meOf(org('a', true, { isSet: true, madeAt: '2026-12-03T12:00:00Z' }), org('b', true, { isSet: false })))).toEqual([
      { org: { id: 'a', label: 'A' }, state: 'made', madeAt: '2026-12-03T12:00:00Z' },
      { org: { id: 'b', label: 'B' }, state: 'notMade' },
    ])
  })

  it('reads an org the node did not say anything about as not known, never as without a key', () => {
    expect(keysOfRootOrgs(meOf(org('a', true))).map((key) => key.state)).toEqual(['notKnown'])
    expect(keysOfRootOrgs(meOf(org('a', true, { isSet: 'yes' }))).map((key) => key.state)).toEqual(['notKnown'])
    expect(keysOfRootOrgs(meOf(org('a', true, null))).map((key) => key.state)).toEqual(['notKnown'])
  })

  it('gives no time for a missing key, or for a time that is not text', () => {
    expect(keysOfRootOrgs(meOf(org('a', true, { isSet: false, madeAt: '2026-12-03T12:00:00Z' })))[0]).not.toHaveProperty('madeAt')
    expect(keysOfRootOrgs(meOf(org('a', true, { isSet: true, madeAt: 5 })))[0]).not.toHaveProperty('madeAt')
    expect(keysOfRootOrgs(meOf(org('a', true, { isSet: true, madeAt: '' })))[0]).not.toHaveProperty('madeAt')
  })
})

describe('the day a key was made', () => {
  const now = new Date(2026, 11, 29, 11)

  it('is a day of this year without its year, and any other with it', () => {
    expect(dayMade(new Date(2026, 11, 3, 12).toISOString(), 'ja', now)).toBe('12月3日')
    expect(dayMade(new Date(2026, 0, 1, 0).toISOString(), 'en', now)).toBe('Jan 1')
    expect(dayMade(new Date(2025, 11, 31, 23).toISOString(), 'ja', now)).toBe('2025年12月31日')
    expect(dayMade(new Date(2025, 11, 31, 23).toISOString(), 'en', now)).toBe('Dec 31, 2025')
  })
})

describe('the command that makes or replaces the key', () => {
  const key = (id: string, state: 'made' | 'notMade') => ({ org: { id, label: 'L' }, state }) as const

  it('names the org, and replaces only a key that is there', () => {
    expect(commandOf(key('acme', 'notMade'))).toBe('agency root-recovery --org acme')
    expect(commandOf(key('acme', 'made'))).toBe('agency root-recovery --org acme --replace')
  })

  it('finishes a change that waits, and cancels a recovery, for that org', () => {
    expect(finishCommandOf(key('acme', 'made'))).toBe('agency root-recover --org acme --finish')
    expect(cancelCommandOf('acme')).toBe('agency root-cancel-recovery --org acme')
  })

  it.each(['acme lab', '-x', 'Acme', 'acme$HOME', ''])('is only a name for an id the node would not have made (%j), so that nothing odd is pasted into a terminal', (id) => {
    expect(commandOf(key(id, 'notMade'))).toBe('agency root-recovery')
    expect(commandOf(key(id, 'made'))).toBe('agency root-recovery')
    expect(finishCommandOf(key(id, 'made'))).toBe('agency root-recover')
    expect(cancelCommandOf(id)).toBe('agency root-cancel-recovery')
  })
})
