import '@/i18n/areas/unitBudget'
import '@/i18n/areas/unitBudgetLines'
import { useSuspenseQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import type { TabProps } from '..'
import type { OrgChart } from '@/api/clientApi'
import { useApi } from '@/api/context'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Gauge } from '@/shared/Gauge'
import { Part } from '@/shared/Part'
import { Region } from '@/shared/Region'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { allocationOf } from './allocationModel'
import { unitBudgetsQuery } from './unitBudgets'
import type { OwnSpend } from './budgetModel'
import { OverLine } from './OverLine'

type AllocationProps = TabProps & { own?: OwnSpend }

/** The units directly below, each with what it spent against its own budget, and what the unit's own team spent. */
export function Allocation(props: AllocationProps) {
  const { t } = useI18n()
  if (!props.chart.units.some(child => child.parent === props.unit)) return null
  return <Region key={`${props.org}/${props.unit}`} what={t.unitBudget.shares} skeleton={<AllocationLoading {...props} />}>
    <AllocationRead {...props} />
  </Region>
}

function AllocationLoading({ chart, unit }: AllocationProps) {
  const { t } = useI18n()
  return <Part title={t.unitBudget.shares} icon="display" beside={<Icon name="display" />} className="budget-allocation"><Loading>
    {chart.units.filter(child => child.parent === unit).map(child => <div className="budget-row share-row" key={child.id}>
      <span>{child.label}</span><Skeleton kind="short" /><Skeleton kind="short" />
    </div>)}
  </Loading></Part>
}

function AllocationRead({ org, chart, unit, own }: AllocationProps) {
  const { data } = useSuspenseQuery(unitBudgetsQuery(useApi(), org))
  if (data.status === 'none') return null
  const split = allocationOf(chart, unit, data.data)
  // The split is of a unit the node has a row for, so the chart it came with names it.
  const name = chart.units.find(one => one.id === unit)!.label
  return <AllocationView org={org} name={name} split={split} own={own} />
}

type Split = ReturnType<typeof allocationOf>

function AllocationView({ org, name, split, own }: { org: string; name: string; split: Split; own: OwnSpend | undefined }) {
  const { t, fmt } = useI18n()
  const { budget, given, rows } = split
  const money = (amount: number) => `$${fmt.integer(amount)}`
  // What is left to give is said only of a unit with a budget that it has not given past.
  const notGiven = budget.capUsd === undefined || budget.exceeded === true ? undefined : t.unitBudget.notGiven(money(budget.capUsd - given))
  return <Part title={t.unitBudget.shares} icon="display" beside={<Icon name="display" />} className="budget-allocation" end={notGiven === undefined ? undefined : <span className="muted">{notGiven}</span>}>
    {budget.exceeded === true && budget.capUsd !== undefined ? <OverLine>{t.unitBudgetLines.overGivenBy(money(given - budget.capUsd))}</OverLine> : null}
    {rows.map(row => <ShareRow key={row.unit.id} org={org} unit={row.unit} budget={row.budget} />)}
    {own === undefined ? null : <OwnRow name={name} own={own} />}
  </Part>
}

/** The unit's own team, which has no budget of its own here, so no bar. */
function OwnRow({ name, own }: { name: string; own: OwnSpend }) {
  const { t, fmt } = useI18n()
  return <div className="budget-row share-row">
    <span>{t.unitBudget.direct(name)}</span><span className="share-none" />
    {own.state === 'loading' ? <Loading quiet><Skeleton kind="short" /></Loading>
      : own.state === 'unread' ? <span className="muted share-unread">{t.unitBudget.noSpend}</span>
        : <span className="share-sum"><b>${fmt.integer(own.amount)}</b></span>}
  </div>
}

function ShareRow({ org, unit, budget }: { org: string; unit: OrgChart['units'][number]; budget: Split['rows'][number]['budget'] }) {
  const { t, fmt } = useI18n()
  const money = (amount: number) => `$${fmt.integer(amount)}`
  const spent = money(budget.spentUsd)
  const cap = budget.capUsd === undefined ? undefined : money(budget.capUsd)
  return <div className="budget-row share-row" data-stand={budget.state === 'ok' ? undefined : budget.state}>
    <Link to="/org/{-$org}/{-$unit}" params={{ org, unit: unit.id }} search={{ tab: 'budget' }}>{unit.label}</Link>
    {budget.capUsd === undefined || cap === undefined
      ? <span className="gauge allocation-unset" aria-hidden="true" />
      : <Gauge label={`${unit.label}: ${t.unitBudget.spentAgainst(cap, spent)}`} value={budget.spentUsd} end={Math.max(budget.capUsd, budget.spentUsd)} startLabel="" />}
    <span className="share-sum"><b>{spent}{budget.partial === true ? '*' : ''}</b> / {cap ?? t.unitBudget.notSet}</span>
  </div>
}
