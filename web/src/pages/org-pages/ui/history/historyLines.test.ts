import type { HistoryChange, HistoryEntry } from '@/api/clientApi'
import { changesOf, daysOf, fits, fittingOf, isFirstKept, linesOf, type Looked, type OwnWords } from './historyLines'
import { signerOf } from './signer'

const kept = (version: number, more: Partial<HistoryEntry> = {}): HistoryEntry => ({ version, changes: [], isKept: true, ...more })
const gone = (version: number): HistoryEntry => ({ version, changes: [], isKept: false })
const own: OwnWords = {
  sayingOf: ({ about, name, member }) => about === 'member' ? { name: name ?? '', rest: ' put in or out', aside: member ?? 'Member' } : undefined,
  subjectOf: (about) => about === 'member' ? 'Member' : undefined,
  recovery: 'recovery key used',
}
const looking = (words: string, kind: Looked['kind'] = 'all'): Looked => ({ words, kind })
const dayOf = (at: string) => at.slice(0, 10)

describe('the lines of a history', () => {
  it('make one gap of the entries not kept that follow each other, and no other', () => {
    expect(linesOf([kept(6), gone(5), gone(4), kept(3), gone(2), kept(1)])).toEqual([{ entry: kept(6) }, { gap: { first: 4, last: 5 } }, { entry: kept(3) }, { gap: { first: 2, last: 2 } }, { entry: kept(1) }])
  })

  it('names the comparison across a gap if the next kept entry gives it', () => {
    const gapIn = (after: Partial<HistoryEntry>) => linesOf([kept(4, after), gone(3), gone(2), kept(1)])[1]
    expect(gapIn({ comparedWith: 1 })).toEqual({ gap: { first: 2, last: 3, comparison: { priorVersion: 1, version: 4 } } })
    expect(gapIn({})).toEqual({ gap: { first: 2, last: 3 } })
    expect(linesOf([gone(3), gone(2), kept(1)])[0]).toEqual({ gap: { first: 2, last: 3 } })
    // Entries that a search left out stand between: the one above the gap is then another.
    expect(linesOf([kept(6, { comparedWith: 1 }), gone(3)])[1]).toEqual({ gap: { first: 3, last: 3 } })
  })

  it('stand under the day they were signed on; one with no time stays with the day over it, and has none when it is the first', () => {
    const days = daysOf(linesOf([gone(4), kept(3, { at: '2026-11-25T10:00:00Z' }), gone(2), kept(1, { at: '2026-11-24T10:00:00Z' })]), dayOf)
    expect(days.map((day) => [day.at, day.lines.length])).toEqual([[undefined, 1], ['2026-11-25T10:00:00Z', 2], ['2026-11-24T10:00:00Z', 1]])
  })
})

describe('the first entry that a node keeps', () => {
  const unchecked = { signature: 'notChecked', changes: ['create the org Acme'] } satisfies Partial<HistoryEntry>

  it('has no known changes where it is not the first of all, and is found by its number alone', () => {
    const entry = kept(7, unchecked)
    expect(isFirstKept(entry)).toBe(true)
    expect(changesOf(entry)).toEqual([])
    expect(fits(entry, looking('create'), own)).toBe(false)
    expect(fits(entry, looking('#7'), own)).toBe(true)
  })

  it('is not one that was compared with another, nor the first of all, nor one that is not kept', () => {
    expect(isFirstKept(kept(7, { ...unchecked, comparedWith: 4 }))).toBe(false)
    expect(isFirstKept(kept(7, { ...unchecked, signature: 'valid' }))).toBe(false)
    expect(isFirstKept(kept(1, unchecked))).toBe(false)
    expect(isFirstKept(gone(7))).toBe(false)
  })
})

describe('a team that went to another node', () => {
  const move = (id: string, node: string): HistoryChange => ({ kind: 'changed', about: 'team', id, name: id, became: { node } })
  const linesFor = (...changeDetails: HistoryChange[]) => changesOf(kept(2, { changes: changeDetails.map((_one, index) => `sentence ${index + 1}`), changeDetails })).map((line) => line.said)

  it('is one line of the two that the node has for it', () => {
    expect(linesFor(move('web', 'Lab'), move('app', 'Lab'), move('web', 'Lab'))).toEqual(['sentence 1', 'sentence 2'])
  })

  it('can be found by either of the two sentences and appears once when both match', () => {
    const team = move('web', 'Lab')
    const entry = kept(2, { changes: ['change team web', 'move team web to the node https://lab.example'], changeDetails: [team, team] })
    for (const words of ['change', 'lab.example', 'team']) expect(fittingOf(entry, looking(words), own)).toHaveLength(1)
  })

  it('never combines unknown changes, other kinds, or moves without the team or destination', () => {
    const team = move('web', 'Lab')
    const changes: HistoryChange[] = [
      { ...team, about: 'member' }, { ...team, about: 'futureSubject' as HistoryChange['about'] },
      { ...team, kind: 'added' }, { ...team, kind: 'removed' },
      { kind: 'changed', about: 'team', became: { node: 'Lab' } }, move('', 'Lab'), move('web', ''),
    ]
    for (const change of changes) {
      expect(linesFor(change, change)).toHaveLength(2)
      expect(linesFor(change, team, change)).toHaveLength(3)
    }
  })

  it('is no reason to leave out a line that says something else', () => {
    const plain: HistoryChange = { kind: 'changed', about: 'team', id: 'web', name: 'web' }
    expect(linesFor(plain, move('web', 'Lab'), plain, move('web', 'Other'), { ...plain, became: { unit: 'Lab' } })).toHaveLength(5)
    expect(changesOf(kept(2, { changes: ['same', 'same'] }))).toHaveLength(2)
  })
})

describe('who signed', () => {
  it('is said only of a valid signature', () => {
    expect(signerOf(kept(1, { signature: 'valid', signedBy: 'root key a' }))).toEqual({ key: 'root', name: undefined, said: 'root key a' })
    for (const signature of ['invalid', 'notChecked', undefined] as const) expect(signerOf(kept(1, { ...(signature === undefined ? {} : { signature }), signedBy: 'root key a', signer: { key: 'root', name: 'Alice' } }))).toBeUndefined()
  })

  it('is not found by a search where it is not said', () => {
    expect(fits(kept(1, { signature: 'valid', signedBy: 'root key a' }), looking('root key'), own)).toBe(true)
    expect(fits(kept(1, { signature: 'invalid', signedBy: 'root key a', signer: { key: 'root', name: 'Alice' } }), looking('root key'), own)).toBe(false)
    expect(fits(kept(1, { signature: 'invalid', signedBy: 'root key a', signer: { key: 'root', name: 'Alice' } }), looking('alice'), own)).toBe(false)
  })

  it('is the holder the node names, by the id where the name is empty, and no one for a recovery key', () => {
    const signed = (more: Partial<HistoryEntry>) => signerOf(kept(1, { signature: 'valid', signedBy: 'the key', ...more }))
    expect(signed({ signer: { key: 'unit', member: 'bob', name: 'Bob' }, unit: 'dev' })).toMatchObject({ key: 'unit', name: 'Bob' })
    expect(signed({ signer: { key: 'root', member: 'alice', name: '' } })).toMatchObject({ key: 'root', name: 'alice' })
    expect(signed({ signer: { key: 'agent' }, unit: 'dev', agent: 'scout' })).toMatchObject({ key: 'agent', name: 'scout' })
    expect(signed({ signer: { key: 'root' } })).toMatchObject({ key: 'root', name: undefined })
    expect(signed({ signer: { key: 'recovery' } })).toMatchObject({ key: 'recovery', name: undefined })
  })
})

describe('the changes that fit', () => {
  const told = (kind: HistoryChange['kind'], id: string, about = 'member') => ({ kind, about: about as HistoryChange['about'], id, name: '' })
  const entry = kept(7, { signature: 'valid', signedBy: 'root key a', signer: { key: 'root', name: 'Alice' }, changes: ['one', 'two', 'three'], changeDetails: [told('added', 'bob'), told('removed', 'carol'), told('added', 'dan', 'somethingNew')] })
  const found = (looked: Looked) => fittingOf(entry, looked, own).map((change) => change.said)

  it('are those of the kind, whatever the sentence says, and of the words, which may be of the thing or of what it is', () => {
    expect(found(looking('', 'added'))).toEqual(['one', 'three'])
    expect(found(looking('carol'))).toEqual(['two'])
    expect(found(looking('member'))).toEqual(['one', 'two'])
    expect(found(looking('put in or out'))).toEqual(['one', 'two'])
    expect(found(looking('carol', 'added'))).toEqual([])
  })

  it('are all of the kind where the words name the entry, by its number or who signed it', () => {
    expect(found(looking('#7'))).toEqual(['one', 'two', 'three'])
    expect(found(looking('ALICE', 'removed'))).toEqual(['two'])
    expect(fits(entry, looking('alice', 'changed'), own)).toBe(false)
  })

  it('matches the category and the holder independently', () => {
    const named = kept(1, { changes: ['A change'], changeDetails: [{ ...told('added', 'member-one'), id: 'id-1', member: 'holder' }] })
    expect(fittingOf(named, looking('Member'), own)).toHaveLength(1)
    expect(fittingOf(named, looking('holder'), own)).toHaveLength(1)
  })

  it('are none of any kind where the node gave no fields', () => {
    const old = kept(1, { changes: ['add member bob'] })
    expect(fits(old, looking('', 'added'), own)).toBe(false)
    expect(fits(old, looking('bob'), own)).toBe(true)
  })
})
