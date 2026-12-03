import { MalformedAnswer } from '../../../api/malformedAnswer'
import { readTargetChange } from './targetChanges'

describe('the answer to a change of a target', () => {
  it('is a held change when the node gives the handle and the message, and never a signed one', () => {
    expect(readTargetChange({ pending: 'abc', message: 'Held.' }, 'acme', 'app')).toStrictEqual({ kind: 'held', data: { pending: 'abc', message: 'Held.' } })
  })

  it('is a signed change when the node gives the version of this org and unit', () => {
    expect(readTargetChange({ org: 'acme', unit: 'app', version: 4 }, 'acme', 'app')).toStrictEqual({ kind: 'changed', data: { org: 'acme', unit: 'app', version: 4 } })
    expect(readTargetChange({ org: 'acme', unit: 'app', version: 0 }, 'acme', 'app')).toStrictEqual({ kind: 'changed', data: { org: 'acme', unit: 'app', version: 0 } })
  })

  it.each([
    ['not an object', 'held'],
    ['null', null],
    ['an array', []],
    ['a held change with no handle', { message: 'Held.', pending: '' }],
    ['a held change with a handle that is not text', { pending: 4, message: 'Held.' }],
    ['a held change with no message', { pending: 'abc', message: '' }],
    ['a held change with a message that is not text', { pending: 'abc', message: 1 }],
    ['a held change that also has a version', { pending: 'abc', message: 'Held.', version: 3 }],
    ['a signed change of another org', { org: 'club', unit: 'app', version: 4 }],
    ['a signed change of another unit', { org: 'acme', unit: 'web', version: 4 }],
    ['a signed change with no version', { org: 'acme', unit: 'app' }],
    ['a signed change with a version that is not whole', { org: 'acme', unit: 'app', version: 1.5 }],
    ['a signed change with a negative version', { org: 'acme', unit: 'app', version: -1 }],
    ['a signed change with a version that is not a number', { org: 'acme', unit: 'app', version: '4' }],
    ['an answer of neither', {}],
  ])('refuses %s as malformed', (_name, raw) => {
    expect(() => readTargetChange(raw, 'acme', 'app')).toThrow(MalformedAnswer)
  })

  it('says which answer was malformed, as the one that reads it knows', () => {
    expect(() => readTargetChange('held', 'acme', 'app')).toThrow('target change object')
    expect(() => readTargetChange({ pending: '', message: 'x' }, 'acme', 'app')).toThrow('held target change')
    expect(() => readTargetChange({ org: 'acme', unit: 'app' }, 'acme', 'app')).toThrow('signed target change')
  })
})
