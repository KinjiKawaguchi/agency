import type { KpiSeries } from '@/api/outcomesApi'
import { useI18n } from '@/i18n'
import { KpiGap } from './KpiGap'
import { formatGoalChange, formatGoalChangeSize, formatGoalValue, isWrittenAsZero } from './format'
import { movementOf } from './movement'
import '@/i18n/areas/unitResults'
import '@/i18n/areas/outcomes'
import '@/i18n/areas/durationUnits'
import '@/i18n/areas/unitPlugins'

/** Where the org's number of a KPI stands: its latest number, how it moved from the number before the period (the baseline), better or worse by the way the KPI says, and why its plugin has none to give. */
export function KpiNow({ series, withChart = false }: { series: KpiSeries; withChart?: boolean }) {
  const { t, locale, fmt } = useI18n()
  const latest = series.points.at(-1)
  const show = (value: number) => formatGoalValue(value, series.kpi, locale, t.durationUnits)
  const { goodWhen } = series.kpi
  return (
    <>
      {latest === undefined ? (
        <>
          <p className="muted">{series.before === undefined ? t.unitResults.noNumber : t.outcomes.noNumbers}</p>
          {series.before === undefined ? null : <p className="muted">{t.outcomes.lastNumber(show(series.before.value), fmt.shortDate(series.before.date))}</p>}
        </>
      ) : (
        <>
          <p className="kpi-value">{show(latest.value)}</p>
          {series.before === undefined ? null : <Movement series={series} from={series.before} to={latest.value} />}
          {withChart ? null : <p className="muted kpi-date">{t.outcomes.lastNumberIn(fmt.shortDate(latest.date))}</p>}
        </>
      )}
      <KpiGap series={series} words={t.unitPlugins.panel} />
      {goodWhen === undefined ? null : <p className="muted kpi-good">{goodWhen === 'higher' ? t.outcomes.higher : t.outcomes.lower}</p>}
    </>
  )
}

/** The movement from the baseline to the latest number; coloured only when the node says which way is better. */
function Movement({ series, from, to }: { series: KpiSeries; from: { date: string; value: number }; to: number }) {
  const { t, locale, fmt } = useI18n()
  const { kpi } = series
  const words = t.outcomes.movement
  const show = (value: number) => formatGoalValue(value, kpi, locale, t.durationUnits)
  const movement = movementOf(from.value, to, kpi.goodWhen, isWrittenAsZero(to - from.value, kpi, locale, t.durationUnits))
  return (
    <p className={`kpi-move${movement.quality === undefined ? '' : ` is-${movement.quality}`}`}>
      {movement.direction === 'unchanged'
        ? words.same(show(from.value), fmt.shortDate(from.date))
        : words.from(words[movement.direction], formatGoalChange(to - from.value, kpi, locale, t.durationUnits), show(from.value), fmt.shortDate(from.date), formatGoalChangeSize(to - from.value, kpi, locale, t.durationUnits))}
      {movement.quality === undefined ? null : <b className="kpi-quality">{words[movement.quality]}</b>}
    </p>
  )
}
