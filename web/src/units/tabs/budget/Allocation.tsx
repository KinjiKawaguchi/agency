import '../../../i18n/areas/unitBudget'
import { useSuspenseQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import type { TabProps } from '..'
import { useApi } from '../../../api/context'
import { useI18n } from '../../../i18n'
import { Gauge } from '../../../shared/Gauge'
import { Region } from '../../../shared/Region'
import { Loading, Skeleton } from '../../../shared/Skeleton'
import { allocationOf } from './allocationModel'
import { unitBudgetsQuery } from './unitBudgets'

export function Allocation(props: TabProps) {
  const { t } = useI18n()
  if (!props.chart.units.some(child => child.parent === props.unit)) return null
  return <Region key={`${props.org}/${props.unit}`} what={t.unitBudget.allocation} skeleton={<AllocationLoading {...props} />}>
    <AllocationRead {...props} />
  </Region>
}

function AllocationLoading({ chart, unit }: TabProps) {
  const { t } = useI18n()
  return <section className="budget-section"><h3>{t.unitBudget.allocation}</h3><Loading>
    <Skeleton kind="short" />
    {chart.units.filter(child => child.parent === unit).map(child => <div className="budget-row" key={child.id}>
      <span>{child.label}</span><Skeleton kind="short" /><Skeleton kind="short" />
    </div>)}
  </Loading></section>
}

function AllocationRead({ org, chart, unit }: TabProps) {
  const { data } = useSuspenseQuery(unitBudgetsQuery(useApi(), org))
  if (data.status === 'none') return null
  return <AllocationView org={org} split={allocationOf(chart, unit, data.data)} />
}

type Split = ReturnType<typeof allocationOf>
function AllocationView({ org, split }: { org: string; split: Split }) {
  const { t, fmt } = useI18n()
  const { budget, given, rows, end } = split
  const money = (amount: number) => `$${fmt.integer(amount)}`
  const edge = budget.capUsd !== undefined && budget.exceeded !== true ? t.unitBudget.unitCap(money(budget.capUsd)) : t.unitBudget.givenTotal(money(given))
  return <section className="budget-section budget-allocation" aria-label={t.unitBudget.allocation}>
    <h3>{t.unitBudget.allocation}</h3>
    <AllocationSummary split={split} />
    {rows.map(row => <div className="budget-row allocation-row" key={row.unit.id}>
      <Link to="/org/{-$org}/{-$unit}" params={{ org, unit: row.unit.id }} search={{ tab: 'budget' }}>{row.unit.label}</Link>
      {row.budget.capUsd === undefined ? <><span className="gauge allocation-unset" aria-hidden="true" /><span>{t.unitBudget.notSet}</span></> : <>
        <Gauge label={`${row.unit.label}: ${money(row.budget.capUsd)}`} value={row.budget.capUsd} end={end} startLabel="$0" endLabel={edge} />
        <span>{money(row.budget.capUsd)}</span>
      </>}
      <span className="allocation-share">{row.budget.capUsd === undefined || budget.capUsd === undefined ? null : budget.capUsd === 0 ? '—' : fmt.percent(row.budget.capUsd / budget.capUsd * 100)}</span>
    </div>)}
    {budget.capUsd === undefined && budget.givenUsd === undefined ? null : <p className="budget-scale"><span>$0</span><span>{edge}</span></p>}
    {budget.exceeded === true && budget.capUsd !== undefined ? <div className="budget-notice">
      <strong>{t.unitBudget.overAllocation}</strong><p>{t.unitBudget.overAllocationDetail(money(given), money(budget.capUsd))}</p>
    </div> : null}
  </section>
}

function AllocationSummary({ split: { budget, given, end } }: { split: Split }) {
  const { t, fmt } = useI18n()
  const money = (amount: number) => `$${fmt.integer(amount)}`
  if (budget.capUsd === undefined) return <p>{budget.givenUsd === undefined ? t.unitBudget.allocationEmpty : t.unitBudget.allocationUncapped}</p>
  const cap = money(budget.capUsd)
  const label = budget.exceeded === true ? t.unitBudget.allocationOver(cap, money(given)) : t.unitBudget.allocationWithin(cap, money(given), money(budget.capUsd - given))
  return <><p>{label}</p><Gauge label={label} value={given} end={end} startLabel="$0"
    endLabel={budget.exceeded === true ? t.unitBudget.givenTotal(money(given)) : t.unitBudget.unitCap(cap)}
    limit={{ at: budget.capUsd, label: t.unitBudget.unitCapPercent(cap), caution: budget.exceeded === true }} /></>
}
