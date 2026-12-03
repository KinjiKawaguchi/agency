import type { OrgChart, UnitBudgets } from '../../../api/clientApi'
import { MalformedAnswer } from '../../../api/malformedAnswer'

/** Missing rows are an unread answer; an answered unit without a cap has no assigned budget. */
export function parentBudget(chart: OrgChart, budgets: UnitBudgets, unit: string) {
  const current = chart.units.find(one => one.id === unit)
  if (current === undefined) throw new MalformedAnswer('missing budget unit')
  if (current.parent === undefined) return undefined
  const parent = chart.units.find(one => one.id === current.parent)
  const budget = budgets.units.find(one => one.unit === current.parent)
  if (parent === undefined || budget === undefined) throw new MalformedAnswer('missing parent budget')
  const others = chart.units.filter(one => one.parent === parent.id && one.id !== unit).map(child => {
    const row = budgets.units.find(one => one.unit === child.id)
    if (row === undefined) throw new MalformedAnswer('missing sibling budget')
    // The node answered without a cap: this child has no assigned budget.
    return row.capUsd === undefined ? 0 : row.capUsd
  }).reduce((sum, amount) => sum + amount, 0)
  return { label: parent.label, cap: budget.capUsd, others }
}
