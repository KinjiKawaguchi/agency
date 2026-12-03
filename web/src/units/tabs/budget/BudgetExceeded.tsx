import '../../../i18n/areas/unitBudgetEditor'
import type { OrgChart, UnitBudgets } from '../../../api/clientApi'
import { useI18n } from '../../../i18n'

export type ExceededBudget = { unit: string; label: string; amounts?: { given: number; cap: number } }

/** The node decides which units exceed; amounts describe the submitted change against the read snapshot. */
export function exceededBudgets(chart: OrgChart, budgets: UnitBudgets, unit: string, value: number | 'clear', exceeded: string[]): ExceededBudget[] {
  const capOf = (id: string) => id === unit ? value === 'clear' ? undefined : value : budgets.units.find(row => row.unit === id)?.capUsd
  return exceeded.map(id => {
    const found = chart.units.find(one => one.id === id)
    const children = chart.units.filter(one => one.parent === id)
    const cap = capOf(id)
    const complete = found !== undefined && children.every(child => budgets.units.some(row => row.unit === child.id))
    // An answered child without a cap has no allocation; an unread child never becomes zero.
    const given = children.reduce((sum, child) => { const amount = capOf(child.id); return sum + (amount === undefined ? 0 : amount) }, 0)
    return { unit: id, label: found === undefined ? id : found.label, ...(complete && cap !== undefined ? { amounts: { given, cap } } : {}) }
  })
}

export function BudgetExceeded({ rows, held }: { rows: ExceededBudget[]; held: boolean }) {
  const { t, fmt } = useI18n()
  const money = (value: number) => `$${fmt.integer(value)}`
  return rows.map(row => <section className="budget-exceeded budget-notice" aria-label={row.label} key={row.unit}>
    <p>{row.label}</p>
    <strong>{held ? t.unitBudgetEditor.heldOverAllocation : t.unitBudgetEditor.overAllocation}</strong>
    {row.amounts === undefined ? null : <p>{(held ? t.unitBudgetEditor.heldOverAllocationDetail : t.unitBudgetEditor.overAllocationDetail)(money(row.amounts.given), money(row.amounts.cap))}</p>}
  </section>)
}
