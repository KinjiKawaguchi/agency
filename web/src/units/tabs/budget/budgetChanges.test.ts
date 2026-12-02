import type { Me, UnitBudgets } from '../../../api/clientApi'
import { budgetChart } from '../../../test/unitBudget'
import { canChangeBudget } from './budgetChangeAccess'
import { budgetAmount, readBudgetChange } from './budgetChanges'
import { parentBudget } from './budgetHint'

describe('budget change answers and inputs', () => {
  it('requires an answered owner on the selected org’s root node', () => {
    const owner: Me = { account: { id: 'alice', label: 'Alice', fingerprint: 'a1' }, orgs: [{ id: 'acme', label: 'Sample', isRoot: true, teams: [] }], funding: [] }
    expect(canChangeBudget(owner, 'acme')).toBe(true)
    expect(canChangeBudget(undefined, 'acme')).toBe(false)
    expect(canChangeBudget(owner, 'other')).toBe(false)
    expect(canChangeBudget({ ...owner, guest: { org: 'acme', member: 'alice' } }, 'acme')).toBe(false)
    expect(canChangeBudget({ ...owner, orgs: [{ ...owner.orgs[0]!, isRoot: false }] }, 'acme')).toBe(false)
  })
  it('distinguishes a held change from a signed definition', () => {
    expect(readBudgetChange({ pending: 'change-1', message: 'Sign it', exceeded: ['design'] }, 'acme', 'research').kind).toBe('held')
    expect(readBudgetChange({ org: 'acme', unit: 'research', version: 2, exceeded: [] }, 'acme', 'research').kind).toBe('changed')
  })
  it.each([null, [], {}, { pending: '', message: 'Sign', exceeded: [] }, { pending: 'id', message: 3, exceeded: [] },
    { pending: 'id', message: 'Sign', exceeded: ['design'], version: 2 }, { pending: 'id', message: 'Sign', exceeded: [7] },
    { org: 'other', unit: 'research', version: 2, exceeded: [] }, { org: 'acme', unit: 'other', version: 2, exceeded: [] },
    { org: 'acme', unit: 'research', version: -1, exceeded: [] }, { org: 'acme', unit: 'research', version: 1.5, exceeded: [] },
  ])('refuses a malformed or mismatched answer %j', raw => {
    expect(() => readBudgetChange(raw, 'acme', 'research')).toThrow()
  })
  it.each(['', '-1', '1.5', 'abc', '1e3', ' 1', '9007199254740992'])('does not send an invalid draft %j', draft => {
    expect(budgetAmount(draft)).toBeUndefined()
  })
  it('allows zero and leaves the server to report its maximum', () => {
    expect(budgetAmount('0')).toBe(0)
    expect(budgetAmount('1000001')).toBe(1000001)
  })
  it('adds only the other direct children, with missing rows refused', () => {
    const units = [{ unit: 'design', capUsd: 100, spentUsd: 0 }, { unit: 'product', capUsd: 30, spentUsd: 0 }, { unit: 'research', capUsd: 50, spentUsd: 0 }, { unit: 'lab', capUsd: 999, spentUsd: 0 }]
    const budgets = { units } as UnitBudgets
    expect(parentBudget(budgetChart, budgets, 'research')).toEqual({ label: 'デザイン', cap: 100, others: 30 })
    expect(parentBudget(budgetChart, budgets, 'design')).toBeUndefined()
    expect(() => parentBudget(budgetChart, { ...budgets, units: units.filter(one => one.unit !== 'product') }, 'research')).toThrow()
  })
})
