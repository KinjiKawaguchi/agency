import type { Kpi } from '../../../../../bindings/Kpi'
import type { Me } from '../../../api/clientApi'
import { ApiError } from '../../../api/errors'
import { POLL_MS } from '../../../api/queries'
import type { HeldTarget } from './heldTargets'
import { complete, loading, unreadable } from '../../../reading/reading'
import { choicesOf, findKpi, heldFrom, heldNow, IDENTITY_READ, isOwnerOfRoot, isRefused, shouldReadChart } from './targetAccess'

const kpi = (id: string): Kpi => ({ id, label: id, kind: 'product', unit: 'count', goodWhen: 'higher' })
const me = (orgs: Me['orgs'], guest?: Me['guest']): Me => ({ account: { id: 'alice', label: 'Alice', fingerprint: 'a1' }, orgs, funding: [], ...(guest === undefined ? {} : { guest }) })
const org = (id: string, isRoot: boolean): Me['orgs'][number] => ({ id, label: id, isRoot, teams: [] })

describe('an answer that says the viewer is not the one to ask', () => {
  it('is a 403 or a 404 of the node, and nothing else', () => {
    expect(isRefused(new ApiError('no', 403))).toBe(true)
    expect(isRefused(new ApiError('no', 404))).toBe(true)
    expect(isRefused(new ApiError('no', 401))).toBe(false)
    expect(isRefused(new ApiError('no', 500))).toBe(false)
    expect(isRefused(new ApiError('no', 503))).toBe(false)
    expect(isRefused(new Error('403'))).toBe(false)
    expect(isRefused(undefined)).toBe(false)
  })
})

describe('the read of the identity for the offer', () => {
  it('is not retried, and is read again every poll only while the node answers it', () => {
    expect(IDENTITY_READ.retry).toBe(false)
    expect(IDENTITY_READ.refetchInterval({ state: { error: null } })).toBe(POLL_MS)
    expect(IDENTITY_READ.refetchInterval({ state: { error: new ApiError('busy', 503) } })).toBe(POLL_MS)
    expect(IDENTITY_READ.refetchInterval({ state: { error: new ApiError('no', 403) } })).toBe(false)
    expect(IDENTITY_READ.refetchInterval({ state: { error: new ApiError('no', 404) } })).toBe(false)
  })
})

describe('the owner of the root’s node', () => {
  it('is an identity that is no guest and is the root of this org', () => {
    expect(isOwnerOfRoot(me([org('acme', true)]), 'acme')).toBe(true)
    expect(isOwnerOfRoot(me([org('other', false), org('acme', true)]), 'acme')).toBe(true)
  })

  it('is not a guest, even of an org it is the root of', () => {
    expect(isOwnerOfRoot(me([org('acme', true)], { member: 'bob', org: 'acme' }), 'acme')).toBe(false)
  })

  it('is not the owner of another org’s root, or of an org whose root key is elsewhere', () => {
    expect(isOwnerOfRoot(me([org('other', true)]), 'acme')).toBe(false)
    expect(isOwnerOfRoot(me([org('acme', false)]), 'acme')).toBe(false)
    expect(isOwnerOfRoot(me([org('acme', false), org('other', true)]), 'acme')).toBe(false)
    expect(isOwnerOfRoot(me([]), 'acme')).toBe(false)
  })
})

describe('the KPIs a target can be set for', () => {
  const kpis = [kpi('a'), kpi('b'), kpi('c')]
  const held = (id: string): HeldTarget => ({ id: 'h', kind: 'setTarget', kpi: id, value: '1', by: '2027-01-31' })

  it('are all of the definition’s when the unit has no target and no change waits', () => {
    expect(choicesOf(kpis, undefined, []).map((one) => one.id)).toEqual(['a', 'b', 'c'])
    expect(choicesOf(kpis, [], []).map((one) => one.id)).toEqual(['a', 'b', 'c'])
  })

  it('leave out the KPIs the unit has a target for, and only those', () => {
    expect(choicesOf(kpis, [{ kpi: 'b', value: '1', by: '2027-01-31' }], []).map((one) => one.id)).toEqual(['a', 'c'])
    expect(choicesOf(kpis, [{ kpi: 'a', value: '1', by: '2027-01-31' }, { kpi: 'c', value: '1', by: '2027-01-31' }], []).map((one) => one.id)).toEqual(['b'])
  })

  it('leave out the KPIs a change waits for, and only those', () => {
    expect(choicesOf(kpis, undefined, [held('c')]).map((one) => one.id)).toEqual(['a', 'b'])
    expect(choicesOf(kpis, [{ kpi: 'a', value: '1', by: '2027-01-31' }], [held('c')]).map((one) => one.id)).toEqual(['b'])
  })
})

describe('what waits', () => {
  const fromNode: HeldTarget = { id: 'n', kind: 'clearTarget', kpi: 'a' }
  const receipt: HeldTarget = { id: 'received', kind: 'setTarget', kpi: 'b', value: '2', by: '2027-02-01' }

  it('is what the node says when nothing was just asked for, or when the node already lists a change of the KPI that was asked', () => {
    expect(heldNow([fromNode], undefined)).toEqual([fromNode])
    expect(heldNow([fromNode], { ...receipt, kpi: fromNode.kpi })).toEqual([fromNode])
  })

  it('is what the node says and the change just asked for, when the node lists others but not that one yet', () => {
    expect(heldNow([fromNode], receipt)).toEqual([fromNode, receipt])
  })

  it('is the change the node was just asked for while the node says nothing yet', () => {
    expect(heldNow([], receipt)).toEqual([receipt])
  })

  it('is nothing when the node says nothing and nothing was asked', () => {
    expect(heldNow([], undefined)).toEqual([])
  })
})

describe('the read of the chart when a change stops waiting', () => {
  it('is once, at the moment it stops, and at no other', () => {
    expect(shouldReadChart(true, false)).toBe(true)
    expect(shouldReadChart(true, true)).toBe(false)
    expect(shouldReadChart(false, false)).toBe(false)
    expect(shouldReadChart(false, true)).toBe(false)
  })
})

describe('the changes the node holds, from the reading of the identity', () => {
  const held: Me = { ...me([org('acme', true)]), rootChanges: [{ id: 'a', org: 'acme', kind: 'clearTarget', member: 'alice', unit: 'app', kpi: 'activation', what: 'x', receivedAt: '2026-11-24T11:00:00Z' }] }

  it('are the changes of the identity once it is read', () => {
    expect(heldFrom(complete(held), 'acme', 'app')).toEqual([{ id: 'a', kind: 'clearTarget', kpi: 'activation' }])
  })

  it('are none while the identity is read, and none when it could not be', () => {
    expect(heldFrom(loading(), 'acme', 'app')).toEqual([])
    expect(heldFrom(unreadable([{ why: 'The node did not answer.' }]), 'acme', 'app')).toEqual([])
  })
})

describe('a KPI by its id', () => {
  const a = kpi('a')
  const b = kpi('b')

  it('is the chart’s when the chart lists it, and the definition’s when only the definition does', () => {
    const chartA = { ...a, label: 'from the chart' }
    const definitionA = { ...a, label: 'from the definition' }
    expect(findKpi('a', [chartA], [definitionA])).toBe(chartA)
    expect(findKpi('b', [chartA], [b])).toBe(b)
    expect(findKpi('b', undefined, [b])).toBe(b)
    expect(findKpi('a', [a], undefined)).toBe(a)
  })

  it('is none when neither lists it, or neither list is there', () => {
    expect(findKpi('c', [a], [b])).toBeUndefined()
    expect(findKpi('a', undefined, undefined)).toBeUndefined()
    expect(findKpi('a', [], [])).toBeUndefined()
  })
})
