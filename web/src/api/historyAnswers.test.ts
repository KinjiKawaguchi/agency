import sample from '../../../testdata/history.sample.json' with { type: 'json' }
import { readHistory } from './historyAnswers'
import { MalformedAnswer } from './malformedAnswer'

const entry = { version: 1, at: '2026-11-24T12:00:00Z', signature: 'valid', signedBy: 'root key 3f9c', follows: true, changes: ['create the org Acme'], isKept: true }
const bad = (change: string): string => change.replaceAll('X', String.fromCodePoint(0x202e))

describe('reading the history answer', () => {
  it('reads the node’s own sample as it is: a kept version, a gap, a version compared across it, and `more`', () => {
    expect(readHistory(sample)).toEqual(sample)
  })

  it('leaves out what the node leaves out, and `more` unless it is true', () => {
    expect(readHistory({ entries: [{ version: 2, changes: [], isKept: false }], more: false })).toEqual({ entries: [{ version: 2, changes: [], isKept: false }] })
  })

  it('makes each change and the signer printable: a character that reorders a line is a mark', () => {
    const read = readHistory({ entries: [{ ...entry, signedBy: bad('root keyX'), changes: [bad('add member boX (Bob)'), 'plain'] }] })
    expect(read.entries[0]?.changes).toEqual(['add member bo? (Bob)', 'plain'])
    expect(read.entries[0]?.signedBy).toBe('root key?')
  })

  it('keeps the unit and the agent whose key signed a version, as the node gave them, and makes them printable', () => {
    const read = readHistory({ entries: [{ ...entry, signedBy: 'agent scout, with key 3f9c of unit dev, marked by the root’s node', unit: bad('deX'), agent: 'scout', note: 'staffing' }] })
    expect(read.entries[0]).toMatchObject({ unit: 'de?', agent: 'scout' })
    expect(read.entries[0]).toHaveProperty('note', 'staffing')
    expect(readHistory({ entries: [entry] }).entries[0]).not.toHaveProperty('unit')
    expect(readHistory({ entries: [entry] }).entries[0]).not.toHaveProperty('agent')
  })

  it('retains a printable note only for a verified agent version', () => {
    const asked = { ...entry, agent: 'scout', note: bad('askX') }
    const read = readHistory({ entries: [asked, { ...asked, signature: 'invalid' }, { ...entry, note: 'unattributed' }] })
    expect(read.entries.map((one) => one.note)).toEqual(['ask?', undefined, undefined])
  })

  it('keeps the fields of the signer and of each change, printable, and a subject it does not know as it came', () => {
    const read = readHistory({ entries: [{ ...entry, signer: { key: 'unit', member: bad('boX'), name: bad('BoX') }, changeDetails: [{ kind: 'removed', about: 'somethingNew', id: bad('dX'), name: '', member: 'bob' }] }] })
    expect(read.entries[0]?.signer).toEqual({ key: 'unit', member: 'bo?', name: 'Bo?' })
    expect(read.entries[0]?.changeDetails).toEqual([{ kind: 'removed', about: 'somethingNew', id: 'd?', name: '', member: 'bob' }])
    expect(readHistory({ entries: [entry] }).entries[0]).not.toHaveProperty('signer')
    expect(readHistory({ entries: [entry] }).entries[0]).not.toHaveProperty('changeDetails')
  })

  const changeWith = (more: object) => readHistory({ entries: [{ ...entry, changeDetails: [{ kind: 'changed', about: 'team', id: 'app', name: 'App', ...more }] }] }).entries[0]?.changeDetails?.[0]

  it('keeps where something was put and what it became, printable', () => {
    expect(changeWith({ place: bad('ProX') })).toEqual({ kind: 'changed', about: 'team', id: 'app', name: 'App', place: 'Pro?' })
    for (const became of [{ weeklyBudgetUsd: 0 }, { weeklyBudgetUsd: 50 }, { role: 'answerer' }, { role: 'member' }, { root: 'newKey' }, { root: 'recoveryStarted' }, { root: 'recoveryCancelled' }]) expect(changeWith({ became })?.became).toEqual(became)
    expect(changeWith({ became: { unit: bad('ScreensX') } })?.became).toEqual({ unit: 'Screens?' })
    expect(changeWith({ became: { node: bad('LabX') } })?.became).toEqual({ node: 'Lab?' })
  })

  it('reads a change as without what it became where the node gives none, or a word that came after this app', () => {
    for (const more of [{}, { became: {} }, { became: { colour: 'red' } }, { became: { role: 'observer' } }, { became: { root: 'split' } }]) {
      expect(changeWith(more)).toEqual({ kind: 'changed', about: 'team', id: 'app', name: 'App' })
    }
  })

  it('takes the fields for the whole of the sentence only where the node says so and the app knows each of them', () => {
    expect(changeWith({})).not.toHaveProperty('saysAll')
    for (const saysAll of [true, false]) expect(changeWith({ saysAll })?.saysAll).toBe(saysAll)
    expect(changeWith({ saysAll: true, became: { role: 'member' } })?.saysAll).toBe(true)
    for (const more of [{ became: {} }, { became: { head: { id: 'bob' } } }, { became: { keyTerms: [{ without: 'until' }] } }, { became: { account: 'bob' } }, { became: { role: 'observer' } }, { colour: 'red' }]) expect(changeWith({ saysAll: true, ...more })?.saysAll).toBe(false)
    expect(changeWith({ colour: 'red' })).not.toHaveProperty('saysAll')
  })

  it('keeps the id of the unit something is in, and leaves the sentence to name the agent of a key', () => {
    expect(changeWith({ saysAll: true, place: 'Finance', unit: 'finance-2' })).toMatchObject({ place: 'Finance', unit: 'finance-2', saysAll: true })
    const ofAgent = changeWith({ saysAll: true, agent: { id: 'scout', name: 'Scout' } })
    expect(ofAgent?.saysAll).toBe(false)
    expect(ofAgent).not.toHaveProperty('agent')
  })

  it('leaves the sentence to say what a thing was before, and each value that no page has words for', () => {
    const budget = changeWith({ saysAll: true, became: { weeklyBudgetUsd: 60 }, was: { weeklyBudgetUsd: 50 } })
    expect(budget).toMatchObject({ became: { weeklyBudgetUsd: 60 }, saysAll: false })
    expect(budget).not.toHaveProperty('was')
    for (const became of [{ custody: 'browser' }, { answeredBy: [{ id: 'carol' }] }, { plannedWeeklyBudgetUsd: 80 }, { step: 'shownToTeams' }]) {
      const line = changeWith({ saysAll: true, became })
      expect(line?.saysAll).toBe(false)
      expect(line).not.toHaveProperty('became')
    }
  })

  it('reads a valid signature with its signer, and an invalid or unchecked one with none: the node gives the signer for a valid signature only', () => {
    expect(readHistory({ entries: [entry] }).entries[0]).toMatchObject({ signature: 'valid', signedBy: 'root key 3f9c' })
    const { signedBy: _none, ...unsigned } = entry
    const read = readHistory({ entries: [{ ...unsigned, signature: 'invalid' }, { ...unsigned, version: 2, signature: 'notChecked' }, { version: 3, changes: [], isKept: false }] })
    expect(read.entries.map((one) => [one.signature, one.signedBy])).toEqual([['invalid', undefined], ['notChecked', undefined], [undefined, undefined]])
  })

  it.each([
    ['place that is not text', { place: 7 }],
    ['outcome that is null', { became: null }],
    ['outcome that is a list', { became: [] }],
    ['outcome that is text', { became: 'more' }],
    ['pair of outcomes', { became: { node: 'Lab', unit: 'Docs' } }],
    ['known and unknown outcome together', { became: { role: 'member', colour: 'red' } }],
    ['budget that is text', { became: { weeklyBudgetUsd: '50' } }],
    ['budget under nothing', { became: { weeklyBudgetUsd: -1 } }],
    ['budget that is no whole number', { became: { weeklyBudgetUsd: 1.5 } }],
    ['unit that is not text', { became: { unit: 7 } }],
    ['node that is not text', { became: { node: null } }],
    ['role that is not text', { became: { role: 1 } }],
    ['step of the root that is not text', { became: { root: {} } }],
    ['mark that is neither', { saysAll: 'yes' }],
    ['unit that is not text', { unit: 7 }],
  ] as const)('refuses a change with a %s', (_what, more) => {
    expect(() => changeWith(more)).toThrow(MalformedAnswer)
  })

  it.each([
    ['no entries', {}],
    ['entries that are not a list', { entries: 'none' }],
    ['a version that is not a whole number', { entries: [{ ...entry, version: 1.5 }] }],
    ['a version of nothing', { entries: [{ ...entry, version: 0 }] }],
    ['a signature it cannot say', { entries: [{ ...entry, signature: 'maybe' }] }],
    ['no kept flag', { entries: [{ ...entry, isKept: undefined }] }],
    ['changes that are not a list', { entries: [{ ...entry, changes: 'create' }] }],
    ['a change that is not text', { entries: [{ ...entry, changes: [7] }] }],
    ['a change that is empty', { entries: [{ ...entry, changes: [''] }] }],
    ['a follows flag that is not one', { entries: [{ ...entry, follows: 'yes' }] }],
    ['a compared version that is not one', { entries: [{ ...entry, comparedWith: 0 }] }],
    ['a time that is empty', { entries: [{ ...entry, at: '' }] }],
    ['a valid signature with no signer', { entries: [{ ...entry, signedBy: undefined }] }],
    ['a valid signature with a signer that is null', { entries: [{ ...entry, signedBy: null }] }],
    ['a signing unit that is empty', { entries: [{ ...entry, unit: '' }] }],
    ['a signing agent that is not text', { entries: [{ ...entry, agent: 7 }] }],
    ['an agent note that is not text', { entries: [{ ...entry, agent: 'scout', note: 7 }] }],
    ['a `more` that is not a flag', { entries: [], more: 'yes' }],
    ['a signer that is not an object', { entries: [{ ...entry, signer: 'root' }] }],
    ['a signer with a key it cannot say', { entries: [{ ...entry, signer: { key: 'other' } }] }],
    ['a signer whose member is empty', { entries: [{ ...entry, signer: { key: 'root', member: '' } }] }],
    ['a signer whose name is not text', { entries: [{ ...entry, signer: { key: 'root', name: 7 } }] }],
    ['change details that are not a list', { entries: [{ ...entry, changeDetails: {} }] }],
    ['change details that do not pair with the changes', { entries: [{ ...entry, changeDetails: [] }] }],
    ['a change of a kind it cannot say', { entries: [{ ...entry, changeDetails: [{ kind: 'moved', about: 'member' }] }] }],
    ['a change about nothing', { entries: [{ ...entry, changeDetails: [{ kind: 'added' }] }] }],
    ['a change whose id is not text', { entries: [{ ...entry, changeDetails: [{ kind: 'added', about: 'member', id: 7 }] }] }],
  ])('refuses the whole answer with %s', (_name, raw) => {
    expect(() => readHistory(raw)).toThrow(MalformedAnswer)
  })
})
