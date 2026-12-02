import { queryOptions, useSuspenseQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import type { ApiClient } from '../../../api/client'
import type { OrgChart } from '../../../api/clientApi'
import { useApi } from '../../../api/context'
import { aboutQuery, POLL_MS } from '../../../api/queries'
import { useI18n } from '../../../i18n'
import { Gauge } from '../../../shared/Gauge'
import { Region } from '../../../shared/Region'
import { Loading, Skeleton } from '../../../shared/Skeleton'
import { breakdownOf, spendOf, teamsOf, type TeamBudget } from './budgetModel'
import { Subscriptions } from './Subscriptions'
import '../../../i18n/areas/unitBudget'
import './budget.css'

interface TabProps { org: string; chart: OrgChart; unit: string }

const spendQuery = (api: ApiClient, org: string, chart: OrgChart, unit: string) => queryOptions({
  queryKey: ['unit-budget', org, chart.version, unit],
  queryFn: async (): Promise<TeamBudget[]> => {
    const readings = await Promise.all(teamsOf(chart, unit).map(async one => {
      try { return { unit: one, answer: await api.budget(org, one.id) } }
      catch (error) { return { unit: one, error: error instanceof Error ? error : new Error(String(error)) } }
    }))
    if (readings.length > 0 && readings.every(one => one.answer === undefined)) throw readings[0]!.error
    return readings
  },
  staleTime: POLL_MS, refetchInterval: POLL_MS,
})

export default function BudgetTab(props: TabProps) {
  const { t } = useI18n()
  return <div className="unit-budget"><section className="budget-section">
    <h3>{t.unitBudget.weekly}</h3>
    <Region key={`${props.org}/${props.unit}`} what={t.unitBudget.weekly} skeleton={<BudgetLoading />}>
      <BudgetAccess {...props} />
    </Region>
  </section></div>
}

function BudgetLoading() {
  const { t } = useI18n()
  return <Loading><Skeleton kind="short" /><Skeleton kind="title" /><p>{t.unitBudget.noBudget}</p></Loading>
}

function BudgetAccess(props: TabProps) {
  const api = useApi()
  const { t } = useI18n()
  const { data: about } = useSuspenseQuery(aboutQuery(api))
  return about.capabilities.includes('budget') ? <BudgetRead {...props} /> : <p>{t.unitBudget.unsupported}</p>
}

function BudgetRead({ org, chart, unit }: TabProps) {
  const api = useApi()
  const { t, fmt } = useI18n()
  const { data, refetch } = useSuspenseQuery(spendQuery(api, org, chart, unit))
  const total = spendOf(data)
  const money = (amount: number) => `$${fmt.integer(Math.round(amount))}`
  return <>
    {total.weekStart === undefined ? null : <p className="muted">{t.unitBudget.since(fmt.shortDate(total.weekStart))}</p>}
    {total.amount === undefined ? <p>{t.unitBudget.noSpend}</p> : <p className="budget-number">{money(total.amount)}</p>}
    <p className="muted">{t.unitBudget.noBudget}</p>
    {total.unread.length === 0 ? null : <div className="budget-notice"><p>{t.unitBudget.unread(total.unread.map(one => one.label).join('、'))}</p>
      {total.amount === undefined ? null : <p>{t.unitBudget.partial}</p>}
      <button className="btn small" onClick={() => void refetch()}>{t.loading.tryAgain}</button></div>}
    <Breakdown org={org} chart={chart} unit={unit} readings={data} />
    {total.amount !== undefined && total.amount > 0 ? <Subscriptions org={org} teams={teamsOf(chart, unit)} /> : null}
  </>
}

function Breakdown({ org, chart, unit, readings }: TabProps & { readings: readonly TeamBudget[] }) {
  const { t, fmt } = useI18n()
  const rows = breakdownOf(chart, unit, readings)
  const total = spendOf(readings)
  const money = (amount: number) => `$${fmt.integer(Math.round(amount))}`
  if (rows.length === 0) return null
  return <section className="budget-section"><h3>{t.unitBudget.breakdown}</h3><p className="muted">{t.unitBudget.breakdownHint}</p>
    {rows.map(row => <div className="budget-row" key={row.unit.id}>
      {row.self ? <span>{t.unitBudget.self}</span> : <Link to="/units" search={{ org, unit: row.unit.id }}>{row.unit.label}</Link>}
      {row.spend.amount === undefined || total.amount === undefined ? <span className="muted budget-unknown">{t.unitBudget.noSpend}</span> : <>
        <Gauge label={t.unitBudget.share(money(row.spend.amount), money(total.amount))} value={row.spend.amount} end={total.amount} startLabel="$0" endLabel={t.unitBudget.total(money(total.amount))} />
        <span>{money(row.spend.amount)}{row.spend.unread.length > 0 ? '*' : ''}</span>
        <span className="budget-share">{total.amount > 0 ? fmt.percent(row.spend.amount / total.amount * 100) : '—'}</span>
      </>}
    </div>)}
    {total.amount === undefined ? null : <p className="budget-scale"><span>$0</span><span>{t.unitBudget.total(money(total.amount))}</span></p>}
  </section>
}
