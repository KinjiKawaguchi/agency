import type { KpiSeries } from '../../../api/outcomesApi'
import { useI18n } from '../../../i18n'
import { formatKpiChange, formatKpiChangeSize, formatKpiValue, isWrittenAsZero } from './format'
import { movementOf } from './movement'
import { ResultsTrend } from './ResultsTrend'
import '../../../i18n/areas/unitResults'
import '../../../i18n/areas/outcomes'
import '../../../i18n/areas/durationUnits'
import '../../../i18n/areas/unitPlugins'

/** One KPI of the org: which way is better, its latest number, and how it moved from the number before the period (the baseline), better or worse by that way. */
export function ResultsKpi({ series, until, days }: { series: KpiSeries; until: string; days: number }) {
  const { t, locale, fmt } = useI18n()
  const latest = series.points.at(-1)
  const show = (value: number) => formatKpiValue(value, series.kpi, locale, t.durationUnits)
  const { goodWhen } = series.kpi
  return (
    <article className="unit-results-kpi" aria-label={series.kpi.label}>
      <h4>{series.kpi.label}</h4>
      {goodWhen === undefined ? null : <p className="muted unit-results-good">{goodWhen === 'higher' ? t.outcomes.higher : t.outcomes.lower}</p>}
      {series.unread ? <p className="muted">{t.unitPlugins.panel.kind}: {t.unitPlugins.panel.unread}</p> : null}
      {latest === undefined ? (
        <>
          <p className="muted">{series.before === undefined ? t.unitResults.noNumber : t.outcomes.noNumbers}</p>
          {series.before === undefined ? null : <p className="muted">{t.outcomes.lastNumber(show(series.before.value), fmt.shortDate(series.before.date))}</p>}
        </>
      ) : (
        <>
          <p className="unit-results-value">{show(latest.value)}</p>
          <p className="muted unit-results-date">{t.outcomes.lastNumberIn(fmt.shortDate(latest.date))}</p>
        </>
      )}
      {latest === undefined || series.before === undefined ? null : <Movement series={series} from={series.before} to={latest.value} />}
      {series.points.length === 0 ? null : <ResultsTrend series={series} until={until} days={days} />}
    </article>
  )
}

/** The movement from the baseline to the latest number, in the old results page's words; coloured only when the node says which way is better. */
function Movement({ series, from, to }: { series: KpiSeries; from: { date: string; value: number }; to: number }) {
  const { t, locale, fmt } = useI18n()
  const { kpi } = series
  const words = t.outcomes.movement
  const show = (value: number) => formatKpiValue(value, kpi, locale, t.durationUnits)
  const movement = movementOf(from.value, to, kpi.goodWhen, isWrittenAsZero(to - from.value, kpi, locale, t.durationUnits))
  return (
    <p className={`unit-results-move${movement.quality === undefined ? '' : ` is-${movement.quality}`}`}>
      {movement.direction === 'unchanged'
        ? words.same(show(from.value), fmt.shortDate(from.date))
        : words.from(words[movement.direction], formatKpiChange(to - from.value, kpi, locale, t.durationUnits), show(from.value), fmt.shortDate(from.date), formatKpiChangeSize(to - from.value, kpi, locale, t.durationUnits))}
      {movement.quality === undefined ? null : <b className="unit-results-quality">{words[movement.quality]}</b>}
    </p>
  )
}
