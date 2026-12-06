import { useSuspenseQuery } from '@tanstack/react-query'
import { lazy, Suspense } from 'react'
import { Link } from '@tanstack/react-router'
import type { TabProps } from '..'
import { useApi } from '../../../api/context'
import { aboutQuery } from '../../../api/queries'
import { useI18n } from '../../../i18n'
import { Gauge } from '../../../shared/Gauge'
import { Region } from '../../../shared/Region'
import { Loading, Skeleton } from '../../../shared/Skeleton'
import { breakdownOf, spendOf, teamsOf, type TeamBudget } from './budgetModel'
import { useBudgetParts } from './useBudgetAccess'
import { spendQuery } from './spend'
import { Subscriptions } from './Subscriptions'
import { Allocation } from './Allocation'
const TokenUse = lazy(() => import('./TokenUse'))
import { UnitWeekly } from './UnitWeekly'
import '../../../i18n/areas/unitBudget'
import './budget.css'

export default function BudgetTab(props: TabProps) {
  const { t } = useI18n()
  return <div className="unit-budget">
    <Region key={`${props.org}/${props.unit}`} what={t.unitBudget.weekly} skeleton={<BudgetLoading />}>
      <BudgetParts {...props} />
    </Region>
  </div>
}

function BudgetLoading() {
  const { t } = useI18n()
  return <section className="budget-section"><h3>{t.unitBudget.weekly}</h3><Loading><Skeleton kind="short" /><Skeleton kind="title" /></Loading></section>
}

function BudgetParts(props: TabProps) {
  const { data: about } = useSuspenseQuery(aboutQuery(useApi()))
  const { t } = useI18n()
  const { spend, funding, allocation, amount, supported } = useBudgetParts(props)
  if (supported === false) return <p>{t.unitBudget.unsupported}</p>
  return <>
    {spend === 'none' ? null : <Region what={t.unitBudget.weekly} skeleton={<BudgetLoading />}>{about.capabilities.includes('unitBudgets') ? <UnitWeekly {...props} /> : <BudgetRead {...props} />}</Region>}
    {allocation === 'none' ? null : <Allocation {...props} />}
    {spend !== 'available' ? null : <Region what={t.unitBudget.breakdown} skeleton={<Loading><Skeleton kind="short" /></Loading>}><BreakdownRead {...props} /></Region>}
    {funding === 'none' || amount === 0 ? null : <Subscriptions org={props.org} teams={teamsOf(props.chart, props.unit)} />}
    <Suspense fallback={null}><TokenUse org={props.org} teams={teamsOf(props.chart, props.unit)} /></Suspense>
  </>
}

function BudgetRead({ org, chart, unit }: TabProps) {
  const api = useApi()
  const { t, fmt, locale } = useI18n()
  const { data: access, refetch } = useSuspenseQuery(spendQuery(api, org, chart, unit))
  if (access.status === 'none') return null
  const data = access.readings
  const total = spendOf(data)
  const money = (amount: number) => `$${fmt.integer(Math.round(amount))}`
  const names = (teams: readonly { label: string }[]) => new Intl.ListFormat(locale === 'en' ? 'en-GB' : 'ja').format(teams.map(one => one.label))
  return <section className="budget-section"><h3>{t.unitBudget.weekly}</h3>
    {total.weekStart === undefined ? null : <p className="muted">{t.unitBudget.since(fmt.shortDate(total.weekStart))}</p>}
    <p className="muted">{t.unitBudget.noBudget}</p>
    {total.amount === undefined ? (total.differentWeeks === undefined ? <p>{t.unitBudget.noSpend}</p> : null) : <p className="budget-number">{money(total.amount)}</p>}
    {total.differentWeeks === undefined ? null : <p className="budget-notice">{t.unitBudget.differentWeeks(names(total.differentWeeks))}</p>}
    {total.unread.length === 0 ? null : <div className="budget-notice"><p>{t.unitBudget.unread(names(total.unread))}</p>
      {total.amount === undefined ? null : <p>{t.unitBudget.partial}</p>}
      <button className="btn small" onClick={() => void refetch()}>{t.loading.tryAgain}</button></div>}
  </section>
}

function BreakdownRead(props: TabProps) {
  const { data } = useSuspenseQuery(spendQuery(useApi(), props.org, props.chart, props.unit))
  return data.status === 'none' ? null : <Breakdown {...props} readings={data.readings} />
}

function Breakdown({ org, chart, unit, readings }: TabProps & { readings: readonly TeamBudget[] }) {
  const { t, fmt } = useI18n()
  const rows = breakdownOf(chart, unit, readings)
  const total = spendOf(readings)
  const money = (amount: number) => `$${fmt.integer(Math.round(amount))}`
  if (rows.length === 0 || total.differentWeeks !== undefined) return null
  return <section className="budget-section"><h3>{t.unitBudget.breakdown}</h3><p className="muted">{t.unitBudget.breakdownHint}</p>
    {rows.map(row => <div className="budget-row" key={row.unit.id}>
      {row.self ? <span>{t.unitBudget.self}</span> : <Link to="/org/{-$org}/{-$unit}" params={{ org, unit: row.unit.id }} search={{ tab: 'budget' }}>{row.unit.label}</Link>}
      {row.spend.amount === undefined || total.amount === undefined ? <span className="muted budget-unknown">{t.unitBudget.noSpend}</span> : <>
        <Gauge label={t.unitBudget.share(money(row.spend.amount), money(total.amount))} value={row.spend.amount} end={total.amount} startLabel="$0" endLabel={t.unitBudget.total(money(total.amount))} />
        <span>{money(row.spend.amount)}{row.spend.unread.length > 0 ? '*' : ''}</span>
        <span className="budget-share">{total.amount > 0 ? fmt.percent(row.spend.amount / total.amount * 100) : '—'}</span>
      </>}
    </div>)}
    {total.amount === undefined ? null : <p className="budget-scale"><span>$0</span><span>{t.unitBudget.total(money(total.amount))}</span></p>}
  </section>
}
