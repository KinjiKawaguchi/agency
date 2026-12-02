import type { KpiSeries } from '../../../api/outcomesApi'
import { useI18n } from '../../../i18n'
import { formatKpiValue } from '../../../outcomes/format'
import { ResultsTrend } from './ResultsTrend'
import '../../../i18n/areas/unitResults'
import '../../../i18n/areas/outcomes'
import '../../../i18n/areas/evaluation'

export function ResultsKpi({ series, until, days }: { series: KpiSeries; until: string; days: number }) {
  const { t, locale, fmt } = useI18n()
  const latest = series.points.at(-1)
  const show = (value: number) => formatKpiValue(value, series.kpi, locale, t.evaluation.units)
  return (
    <article className="unit-results-kpi" aria-label={series.kpi.label}>
      <h4>{series.kpi.label}</h4>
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
      {series.points.length === 0 ? null : <ResultsTrend series={series} until={until} days={days} />}
    </article>
  )
}
