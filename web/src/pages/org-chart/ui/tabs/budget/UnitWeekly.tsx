import '@/i18n/areas/unitBudget'
import '@/i18n/areas/unitBudgetLines'
import type { ReactNode } from 'react'
import { useSuspenseQuery } from '@tanstack/react-query'
import type { TabProps } from '..'
import { useApi } from '@/api/context'
import { MalformedAnswer } from '@/api/malformedAnswer'
import { useI18n } from '@/i18n'
import { BudgetActions } from './BudgetActions'
import { overBy } from './budgetModel'
import { OverLine } from './OverLine'
import { Gauge } from '@/shared/Gauge'
import { Part } from '@/shared/Part'
import { unitBudgetsQuery } from './unitBudgets'

export function Weekly({ weekStart, end, children }: { weekStart: string | undefined; end?: ReactNode; children: ReactNode }) {
  const { t, fmt } = useI18n()
  const about = <>
    {weekStart === undefined ? null : <span>{t.unitBudget.since(fmt.shortDate(weekStart))}<br /></span>}
    {t.unitBudgetLines.about}
  </>
  return <Part title={t.unitBudgetLines.weekly} icon="budget" className="budget-weekly" about={about} end={end}>{children}</Part>
}

/** The unit frame and its state are distinct from the sum of team plans. */
export function UnitWeekly(props: TabProps) {
  const { org, unit } = props
  const { data } = useSuspenseQuery(unitBudgetsQuery(useApi(), org))
  const { t, fmt } = useI18n()
  if (data.status === 'none') return null
  const row = data.data.units.find(one => one.unit === unit)
  if (row === undefined) throw new MalformedAnswer('missing unit budget')
  const money = (amount: number) => `$${fmt.integer(amount)}`
  const spent = money(row.spentUsd)
  const cap = row.capUsd === undefined ? undefined : money(row.capUsd)
  // A sum that is not whole is past its budget by an amount that is not known.
  const over = row.capUsd === undefined || row.partial === true ? undefined : overBy(row.spentUsd, row.capUsd, money)
  // What is left is said only of a whole amount that is not past its budget.
  const left = row.capUsd === undefined || row.partial === true || row.state === 'over' ? undefined : money(Math.max(0, row.capUsd - row.spentUsd))
  return <BudgetActions {...props} budgets={data.data}>{controls => <Weekly weekStart={data.data.weekStart} end={cap === undefined ? undefined : controls.change}>
    {controls.notices}
    {row.partial === true ? <p>{t.unitBudget.partial}</p> : null}
    <div className="budget-sum">
      <span className="budget-number">{spent}</span>
      {cap === undefined ? null : <span className="muted">/ {cap}</span>}
      {left === undefined ? null : <small className="muted">{t.unitBudget.remaining(left)}</small>}
    </div>
    {row.capUsd === undefined || cap === undefined ? <div className="budget-unset"><span>{t.unitBudgetLines.none}</span>{controls.change}</div> : <>
      <div data-stand={row.state}>
        <Gauge value={row.spentUsd} end={Math.max(row.capUsd, row.spentUsd)} label={t.unitBudget.spentAgainst(cap, spent)} startLabel="" />
      </div>
      {row.state === 'over' ? <OverLine>{over === undefined ? t.unitBudgetLines.over : t.unitBudgetLines.overBy(over)}</OverLine> : null}
    </>}
  </Weekly>}</BudgetActions>
}
