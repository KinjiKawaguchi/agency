import '../../../i18n/areas/unitBudget'
import { useSuspenseQuery } from '@tanstack/react-query'
import type { TabProps } from '..'
import { useApi } from '../../../api/context'
import { MalformedAnswer } from '../../../api/malformedAnswer'
import { useI18n } from '../../../i18n'
import { Gauge } from '../../../shared/Gauge'
import { unitBudgetsQuery } from './unitBudgets'

/** The unit frame and its state are distinct from the sum of team plans. */
export function UnitWeekly({ org, unit }: TabProps) {
  const { data } = useSuspenseQuery(unitBudgetsQuery(useApi(), org))
  const { t, fmt } = useI18n()
  if (data.status === 'none') return null
  const row = data.data.units.find(one => one.unit === unit)
  if (row === undefined) throw new MalformedAnswer('missing unit budget')
  const money = (amount: number) => `$${fmt.integer(Math.round(amount))}`
  const spent = money(row.spentUsd)
  const cap = row.capUsd === undefined ? undefined : money(row.capUsd)
  return <section className="budget-section"><h3>{t.unitBudget.weekly}</h3>
    <p className="muted">{t.unitBudget.since(fmt.shortDate(data.data.weekStart))}</p>
    {cap === undefined ? <p className="muted">{t.unitBudget.noBudget}</p> : null}
    {row.partial === true ? <p>{t.unitBudget.partial}</p> : null}
    <p><span className="budget-number">{spent}</span>{cap === undefined ? null : <> <span className="muted">{t.unitBudget.cap(cap)}</span></>}</p>
    {row.capUsd === undefined || cap === undefined ? null : <>
      <Gauge value={row.spentUsd} end={Math.max(row.capUsd, row.spentUsd)} label={t.unitBudget.spentAgainst(cap, spent)} startLabel="$0"
        endLabel={row.spentUsd > row.capUsd ? t.unitBudget.spentTotal(spent) : t.unitBudget.capPercent(cap)}
        limit={{ at: row.capUsd, label: t.unitBudget.capPercent(cap), caution: row.state === 'over' }} />
      {row.partial === true ? null : <p>{row.state === 'over' ? t.unitBudget.beyond(money(Math.max(0, row.spentUsd - row.capUsd))) : t.unitBudget.remaining(money(Math.max(0, row.capUsd - row.spentUsd)))}</p>}
      {row.state === 'over' ? <div className="budget-notice"><strong>{t.unitBudget.overSpend}</strong><p>{t.unitBudget.overSpendDetail(cap, spent)}</p></div> : null}
    </>}
  </section>
}
