import type { Me } from '../api/clientApi'
import { commandOf, keysOfRootOrgs, worstOf } from './recoveryKeys'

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

describe('the one state the row says for several orgs', () => {
  const keys = (...states: Array<'made' | 'notMade' | 'notKnown'>) => states.map((state, index) => ({ org: { id: `o${index}`, label: `O${index}` }, state }))

  it('is the worst: missing, then not known, then made', () => {
    expect(worstOf(keys('made', 'notMade', 'notKnown'))).toBe('notMade')
    expect(worstOf(keys('made', 'notKnown'))).toBe('notKnown')
    expect(worstOf(keys('made', 'made'))).toBe('made')
  })

  it('is nothing for no org', () => {
    expect(worstOf([])).toBeUndefined()
  })
})

describe('the command that makes or replaces the key', () => {
  const key = (id: string, state: 'made' | 'notMade') => ({ org: { id, label: 'L' }, state }) as const

  it('names the org, and replaces only a key that is there', () => {
    expect(commandOf(key('acme', 'notMade'))).toBe('agency root-recovery --org acme')
    expect(commandOf(key('acme', 'made'))).toBe('agency root-recovery --org acme --replace')
  })

  it('shows only its name for an id the node would not have made, so that nothing odd is pasted into a terminal', () => {
    expect(commandOf(key('acme; rm -rf', 'notMade'))).toBe('agency root-recovery')
    expect(commandOf(key('-x', 'made'))).toBe('agency root-recovery')
  })
})
