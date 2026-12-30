import { agentPermissions as answer } from '../test/permissions'
import { MalformedAnswer } from './malformedAnswer'
import { readPermissions } from './permissionsAnswers'

const subject = { org: 'acme', id: 'app-lead', kind: 'agent', version: 14 } as const
const change = answer.groups[2]!
const withChange = (group: unknown) => ({ ...answer, groups: answer.groups.map((item) => item.id === 'change' ? group : item) })

describe('an answer about one member of one chart', () => {
  it('preserves the exact levels, limits and places reported by the node', () => {
    expect(readPermissions(answer, subject)).toEqual(answer)
  })

  it.each([{ id: 'other' }, { kind: 'person' }, { org: 'other' }, { version: 15 }, { asOf: 'now' }, { groups: [] }])('refuses a different or incomplete answer %j', (patch) => {
    expect(() => readPermissions({ ...answer, ...patch }, subject)).toThrow(MalformedAnswer)
  })

  it('discards unknown or narrowed lines without guessing their level', () => {
    const first = change.lines[0]
    const unknown = [{ action: 'deleteAll' }, { rule: 'future' }, { level: 'maybe' }, { scope: { unit: 'app', only: 'x' } }]
    const lines = [...change.lines, ...unknown.map((fields) => ({ ...first, ...fields }))]
    expect(readPermissions(withChange({ ...change, lines }), subject)).toEqual(answer)
  })

  it('does not show an action whose limits are missing or ambiguous', () => {
    expect(readPermissions(withChange({ ...change, units: [] }), subject).groups[2]?.lines).toEqual([])
    const unit = change.units![0]
    expect(() => readPermissions(withChange({ ...change, units: [unit, unit] }), subject)).toThrow(MalformedAnswer)
    expect(() => readPermissions(withChange({ ...change, units: [{ ...unit, perHour: -1 }] }), subject)).toThrow(MalformedAnswer)
  })
})
