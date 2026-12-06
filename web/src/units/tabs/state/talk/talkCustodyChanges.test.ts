import { MalformedAnswer } from '../../../../api/malformedAnswer'
import { letsBrowsers, readTalkCustodyChange } from './talkCustodyChanges'

describe('reading the answer to a change of who may write to a team’s agents', () => {
  it('reads a held change and a signed version as what they are', () => {
    expect(readTalkCustodyChange({ pending: 'p1', message: 'Sign it' }, 'acme', 'app')).toEqual({ kind: 'held', data: { pending: 'p1', message: 'Sign it' } })
    expect(readTalkCustodyChange({ org: 'acme', team: 'app', version: 4 }, 'acme', 'app')).toEqual({ kind: 'changed', data: { org: 'acme', team: 'app', version: 4 } })
  })

  it.each([
    ['another org', { org: 'other', team: 'app', version: 4 }],
    ['another team', { org: 'acme', team: 'web', version: 4 }],
    ['no version', { org: 'acme', team: 'app' }],
    ['a version that is not a whole number', { org: 'acme', team: 'app', version: 1.5 }],
    ['a held change with no message', { pending: 'p1' }],
    ['a held change that also names a version', { pending: 'p1', message: 'Sign it', version: 4 }],
    ['a list', []],
  ])('refuses an answer for %s', (_, raw) => {
    expect(() => readTalkCustodyChange(raw, 'acme', 'app')).toThrow(MalformedAnswer)
  })

  it('says browsers may write only where the list names them', () => {
    expect(letsBrowsers(['hardware', 'browser'])).toBe(true)
    expect(letsBrowsers(['hardware'])).toBe(false)
    expect(letsBrowsers(undefined)).toBe(false)
  })
})
