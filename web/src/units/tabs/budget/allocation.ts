import type { OrgChart, UnitBudgets } from '../../../api/clientApi'
import { MalformedAnswer } from '../../../api/malformedAnswer'

/** The chart supplies direct children; amounts and the excess flag come from the node. */
export function allocationOf(chart: OrgChart, unit: string, answer: UnitBudgets) {
  const budget = answer.units.find(row => row.unit === unit)
  if (budget === undefined) throw new MalformedAnswer('missing unit budget')
  const rows = chart.units.filter(child => child.parent === unit).map(child => {
    const reading = answer.units.find(row => row.unit === child.id)
    if (reading === undefined) throw new MalformedAnswer('missing child budget')
    return { unit: child, budget: reading }
  })
  // Absence means no child has a budget, not an unanswered read. Only that known empty split is zero.
  const given = budget.givenUsd === undefined ? 0 : budget.givenUsd
  const end = budget.capUsd === undefined ? given : Math.max(budget.capUsd, given)
  return { budget, rows, given, end }
}
