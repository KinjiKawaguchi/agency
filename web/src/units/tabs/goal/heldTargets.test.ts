import type { Me, RootChangeRef } from '../../../api/clientApi'
import { heldTargetOfRequest, heldTargetsOf } from './heldTargets'

const change = (extra: Partial<RootChangeRef>): RootChangeRef => ({ id: 'c', org: 'acme', kind: 'setTarget', member: 'alice', what: 'x', receivedAt: '2026-11-24T11:00:00Z', ...extra })
const me = (rootChanges?: RootChangeRef[]): Me => ({ account: { id: 'alice', label: 'Alice', fingerprint: 'a1' }, orgs: [], funding: [], ...(rootChanges === undefined ? {} : { rootChanges }) })

describe('the held changes of a unit’s targets', () => {
  it('are the two kinds of a target for this org and unit, with their fields, in the node’s order', () => {
    const held = heldTargetsOf(me([
      change({ id: 'a', unit: 'app', kpi: 'activation', value: '45', by: '2027-03-31' }),
      change({ id: 'b', kind: 'clearTarget', unit: 'app', kpi: 'revenue' }),
    ]), 'acme', 'app')
    expect(held).toStrictEqual([
      { id: 'a', kind: 'setTarget', kpi: 'activation', value: '45', by: '2027-03-31' },
      { id: 'b', kind: 'clearTarget', kpi: 'revenue' },
    ])
  })

  it('are none when the node gives no held change', () => {
    expect(heldTargetsOf(me(), 'acme', 'app')).toStrictEqual([])
  })

  it('leave out another unit, another org, another kind of change, and a change with no KPI', () => {
    const held = heldTargetsOf(me([
      change({ id: 'a', unit: 'web', kpi: 'activation', value: '45', by: '2027-03-31' }),
      change({ id: 'b', org: 'club', unit: 'app', kpi: 'activation', value: '45', by: '2027-03-31' }),
      change({ id: 'c', kind: 'setUnitBudget', unit: 'app', kpi: 'activation' }),
      change({ id: 'd', kind: 'setAim', unit: 'app', kpi: 'activation' }),
      change({ id: 'e', unit: 'app' }),
      change({ id: 'f', kind: 'clearTarget', unit: 'app' }),
      change({ id: 'g', unit: 'app', kpi: 'revenue', value: '1', by: '2027-01-31' }),
    ]), 'acme', 'app')
    expect(held.map((one) => one.id)).toEqual(['g'])
  })

  it('keeps a set change that lost its value or its day without them, to be worded as a change of a target', () => {
    expect(heldTargetsOf(me([change({ id: 'a', unit: 'app', kpi: 'activation' })]), 'acme', 'app')).toStrictEqual([{ id: 'a', kind: 'setTarget', kpi: 'activation' }])
  })
})

describe('the change the node was just asked for', () => {
  it('is held as what was asked, until the node says it itself', () => {
    expect(heldTargetOfRequest({ kind: 'set', input: { kpi: 'activation', value: '45', by: '2027-03-31' } })).toStrictEqual({ id: 'received', kind: 'setTarget', kpi: 'activation', value: '45', by: '2027-03-31' })
    expect(heldTargetOfRequest({ kind: 'clear', input: { kpi: 'activation' } })).toStrictEqual({ id: 'received', kind: 'clearTarget', kpi: 'activation' })
  })
})
