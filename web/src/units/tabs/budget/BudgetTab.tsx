import { useSuspenseQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import type { OrgChart } from '../../../api/clientApi'
import { useApi } from '../../../api/context'
import { aboutQuery } from '../../../api/queries'
import { useI18n } from '../../../i18n'
import { Gauge } from '../../../shared/Gauge'
import { Region } from '../../../shared/Region'
import { Loading, Skeleton } from '../../../shared/Skeleton'
import { breakdownOf, spendOf, teamsOf, type TeamBudget } from './budgetModel'
import { useFundingAccess } from './useFundingAccess'
import { spendQuery } from './spend'
import { Subscriptions } from './Subscriptions'
import '../../../i18n/areas/unitBudget'
import './budget.css'

interface TabProps { org: string; chart: OrgChart; unit: string }

export default function BudgetTab(props: TabProps) {
  const { t } = useI18n()
  return <div className="unit-budget">
    <Region key={`${props.org}/${props.unit}`} what={t.unitBudget.weekly} skeleton={<BudgetLoading />}>
      <BudgetAccess {...props} />
    </Region>
  </div>
}

function BudgetLoading() {
  const { t } = useI18n()
  return <section className="budget-section"><h3>{t.unitBudget.weekly}</h3><Loading><Skeleton kind="short" /><Skeleton kind="title" /><p>{t.unitBudget.noBudget}</p></Loading></section>
}

function BudgetAccess(props: TabProps) {
  const api = useApi()
  const { t } = useI18n()
  const { data: about } = useSuspenseQuery(aboutQuery(api))
  return about.capabilities.includes('budget') ? <OwnerBudget {...props} /> : <p>{t.unitBudget.unsupported}</p>
}

function OwnerBudget(props: TabProps) {
  const access = useFundingAccess()
  if (access === 'none') return null
  return access === 'loading' ? <BudgetLoading /> : <BudgetRead {...props} />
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
    {total.amount === undefined ? (total.differentWeeks === undefined ? <p>{t.unitBudget.noSpend}</p> : null) : <p className="budget-number">{money(total.amount)}</p>}
    <p className="muted">{t.unitBudget.noBudget}</p>
    {total.differentWeeks === undefined ? null : <p className="budget-notice">{t.unitBudget.differentWeeks(names(total.differentWeeks))}</p>}
    {total.unread.length === 0 ? null : <div className="budget-notice"><p>{t.unitBudget.unread(names(total.unread))}</p>
      {total.amount === undefined ? null : <p>{t.unitBudget.partial}</p>}
      <button className="btn small" onClick={() => void refetch()}>{t.loading.tryAgain}</button></div>}
    <Breakdown org={org} chart={chart} unit={unit} readings={data} />
    {total.amount !== undefined && total.amount > 0 ? <Subscriptions org={org} teams={teamsOf(chart, unit)} /> : null}
  </section>
}

function Breakdown({ org, chart, unit, readings }: TabProps & { readings: readonly TeamBudget[] }) {
  const { t, fmt } = useI18n()
  const rows = breakdownOf(chart, unit, readings)
  const total = spendOf(readings)
  const money = (amount: number) => `$${fmt.integer(Math.round(amount))}`
  if (rows.length === 0 || total.differentWeeks !== undefined) return null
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
