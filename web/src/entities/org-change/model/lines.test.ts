import { linesOf } from './lines'

const changes = ['make bob the head of team app', 'remove agent scout']
const head = { kind: 'changed', about: 'team', id: 'app', name: 'App', became: { head: { id: 'bob', name: 'Bob' } }, saysAll: true } as const
const removal = { kind: 'removed', about: 'agent', id: 'scout', name: 'Scout', saysAll: true } as const

describe('the lines of a change that waits for a signature', () => {
  it('pairs each sentence with its fields, in the order of the node', () => {
    expect(linesOf({ changes, changeDetails: [head, removal] })).toEqual([{ said: changes[0], fields: head }, { said: changes[1], fields: removal }])
  })

  it('keeps every sentence, each without fields, where the node gives none or some that cannot be read', () => {
    const alone = changes.map((said) => ({ said, fields: undefined }))
    for (const changeDetails of [undefined, null, 'none', [], [head], [head, removal, removal], [head, { ...removal, kind: 'gone' }], [head, { ...removal, name: 7 }]]) expect(linesOf({ changes, changeDetails })).toEqual(alone)
  })

  it('keeps the fields of a line whose value came after this app, marked as saying less than the sentence', () => {
    const later = { ...head, became: { colour: 'red' } }
    const { became: _became, ...rest } = head
    expect(linesOf({ changes, changeDetails: [later, removal] })[0]).toEqual({ said: changes[0], fields: { ...rest, saysAll: false } })
  })
})
