import type { KpiSeries } from '../../../api/outcomesApi'
import { TrendChart } from '../../../evaluation/TrendChart'
import { daysEnding, niceMax } from '../../../evaluation/series'
import { useI18n } from '../../../i18n'
import { formatKpiAxis, formatKpiValue } from '../../../outcomes/format'
import '../../../i18n/areas/outcomes'
import '../../../i18n/areas/evaluation'
import '../../../evaluation/evaluation.css'

/** The shared chart has a zero floor; negative series keep every signed number in a list. */
export function ResultsTrend({ series, until, days }: { series: KpiSeries; until: string; days: number }) {
  const { t, locale, fmt } = useI18n()
  const { kpi, points } = series
  const show = (value: number) => formatKpiValue(value, kpi, locale, t.evaluation.units)
  if (points.some((point) => point.value < 0)) return (
    <ul className="unit-results-numbers" aria-label={t.outcomes.listed}>
      {points.map((point) => <li key={point.date}><span className="muted">{fmt.shortDate(point.date)}</span><span>{show(point.value)}</span></li>)}
    </ul>
  )
  const dates = daysEnding(until, days)
  const byDate = new Map(points.map((point) => [point.date, point.value]))
  const values = dates.map((date) => byDate.get(date) ?? null)
  return <TrendChart
    dates={dates}
    lines={[{ key: kpi.id, label: kpi.label, color: 'var(--series-1)', values }]}
    max={niceMax(Math.max(...points.map((point) => point.value)))}
    format={show}
    tickFormat={(value) => formatKpiAxis(value, kpi, locale, t.evaluation.units)}
    label={t.outcomes.trend(kpi.label)}
    noData={t.outcomes.chartNoData}
  />
}
