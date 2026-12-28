import '@/i18n/areas/unitBudget'
import { useSuspenseQuery } from '@tanstack/react-query'
import type { TabProps } from '..'
import { useApi } from '@/api/context'
import { MalformedAnswer } from '@/api/malformedAnswer'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import '@/shared/part.css'
import { BudgetActions } from './BudgetActions'
import { Gauge } from '@/shared/Gauge'
import { unitBudgetsQuery } from './unitBudgets'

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
  const difference = row.capUsd === undefined ? undefined : row.spentUsd - row.capUsd
  const excess = difference !== undefined && difference > 0 && money(difference) !== '$0' ? money(difference) : undefined
  // What is left is said only of a whole amount that is not past its budget.
  const left = row.capUsd === undefined || row.partial === true || row.state === 'over' ? undefined : money(Math.max(0, row.capUsd - row.spentUsd))
  return <BudgetActions {...props} budgets={data.data}>{controls => <section className="part" aria-label={t.unitBudget.weekly}><div className="part-head budget-heading"><Icon name="budget" /><h3>{t.unitBudget.weekly}</h3>{controls.heading}</div>
    <p className="muted">{t.unitBudget.since(fmt.shortDate(data.data.weekStart))}</p>
    {cap === undefined ? <p className="muted">{t.unitBudget.noBudget}</p> : null}
    {row.partial === true ? <p>{t.unitBudget.partial}</p> : null}
    <div className="budget-amount"><p className="budget-sum"><span className="budget-number">{spent}</span>{cap === undefined ? null : <> <span className="muted">{t.unitBudget.cap(cap)}</span></>}{left === undefined ? null : <> <small className="muted">{t.unitBudget.remaining(left)}</small></>}</p>{controls.remove}</div>
    {row.capUsd === undefined || cap === undefined ? null : <>
      <Gauge value={row.spentUsd} end={Math.max(row.capUsd, row.spentUsd)} label={t.unitBudget.spentAgainst(cap, spent)} startLabel="$0"
        endLabel={row.spentUsd > row.capUsd ? t.unitBudget.spentTotal(spent) : undefined}
        limit={{ at: row.capUsd, label: t.unitBudget.capPercent(cap), caution: row.state === 'over' }} />
      {row.partial === true || row.state !== 'over' || excess === undefined ? null : <p>{t.unitBudget.beyond(excess)}</p>}
      {row.state === 'over' ? <div className="budget-notice"><strong>{t.unitBudget.overSpend}</strong><p>{t.unitBudget.overSpendDetail(cap, spent)}</p></div> : null}
    </>}
  </section>}</BudgetActions>
}
