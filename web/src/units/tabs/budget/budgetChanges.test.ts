import { unitBudget as enBudget } from '../../../i18n/en/unitBudget'
import { unitBudget as jaBudget } from '../../../i18n/ja/unitBudget'
import { unitBudgetEditor as enEditor } from '../../../i18n/en/unitBudgetEditor'
import { unitBudgetEditor as jaEditor } from '../../../i18n/ja/unitBudgetEditor'
import type { Me, UnitBudgets } from '../../../api/clientApi'
import { budgetChart } from '../../../test/unitBudget'
import { canChangeBudget } from './budgetChangeAccess'
import { budgetAmount, readBudgetChange } from './budgetChanges'
import { exceededBudgets } from './BudgetExceeded'
import { parentBudget } from './budgetHint'

describe('budget change answers and inputs', () => {
  it('uses the approved change verbs and preserves the English button', () => {
    expect(jaEditor.requestBudgetChange).toBe('変更を送る')
    expect(jaEditor.budgetDraftOver('$130', '$100')).toBe('この値だと、配った合計が $130 になり、上の単位の予算 $100 を超えます。変更は送れます。')
    expect(enEditor.requestBudgetChange).toBe('Ask for the change')
  })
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

describe('the node’s exceeded budget notice', () => {
  it('uses the same approved words as the allocation notice in both languages', () => {
    for (const [budget, editor] of [[enBudget, enEditor], [jaBudget, jaEditor]] as const) {
      expect(editor.overAllocation).toBe(budget.overAllocation)
      expect(editor.overAllocationDetail('$50', '$40')).toBe(budget.overAllocationDetail('$50', '$40'))
    }
  })
  const budgets = { units: [{ unit: 'design', capUsd: 100 }, { unit: 'product', capUsd: 30 }, { unit: 'research', capUsd: 50 }, { unit: 'lab', capUsd: 50 }] } as UnitBudgets
  it('uses the submitted value for the changed unit and its parent’s direct allocations', () => {
    expect(exceededBudgets(budgetChart, budgets, 'research', 80, ['design', 'research'])).toEqual([
      { unit: 'design', label: 'デザイン', amounts: { given: 110, cap: 100 } },
      { unit: 'research', label: '調査', amounts: { given: 50, cap: 80 } },
    ])
    expect(exceededBudgets(budgetChart, budgets, 'research', 40, [])).toEqual([])
  })
  it('never supplies a missing cap or an unread child amount', () => {
    expect(exceededBudgets(budgetChart, budgets, 'research', 'clear', ['research'])).toEqual([{ unit: 'research', label: '調査' }])
    const unread = { ...budgets, units: budgets.units.filter(row => row.unit !== 'lab') }
    expect(exceededBudgets(budgetChart, unread, 'research', 40, ['research'])).toEqual([{ unit: 'research', label: '調査' }])
  })
})
