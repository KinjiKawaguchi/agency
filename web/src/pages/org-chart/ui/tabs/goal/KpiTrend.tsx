import type { KpiSeries } from '@/api/outcomesApi'
import { TrendChart } from '@/trends/TrendChart'
import { daysEnding, niceMax } from '@/trends/series'
import { useI18n } from '@/i18n'
import { formatKpiAxis, formatKpiValue } from './format'
import '@/i18n/areas/outcomes'
import '@/i18n/areas/durationUnits'

/** The shared chart has a zero floor; negative series keep every signed number in a list. */
export function KpiTrend({ series, until, days, mark, isJoined = false }: { series: Pick<KpiSeries, 'kpi' | 'points'>; until: string; days: number; mark?: { value: number; label: string }; isJoined?: boolean }) {
  const { t, locale, fmt } = useI18n()
  const { kpi, points } = series
  const show = (value: number) => formatKpiValue(value, kpi, locale, t.durationUnits)
  if (points.some((point) => point.value < 0)) return (
    <ul className="kpi-listed" aria-label={t.outcomes.listed}>
      {points.map((point) => <li key={point.date}><span className="muted">{fmt.shortDate(point.date)}</span><span>{show(point.value)}</span></li>)}
    </ul>
  )
  const dates = daysEnding(until, days)
  // A mark under the chart's floor would be drawn outside the plot.
  const drawnMark = mark !== undefined && mark.value >= 0 ? mark : undefined
  const byDate = new Map(points.map((point) => [point.date, point.value]))
  const values = dates.map((date) => byDate.get(date) ?? null)
  return <TrendChart
    dates={dates}
    lines={[{ key: kpi.id, label: kpi.label, color: 'var(--series-1)', values }]}
    max={niceMax(Math.max(...points.map((point) => point.value), mark?.value ?? 0 /* stand-in-ok(optional): a chart with no mark has nothing to make room for */))}
    mark={drawnMark}
    isJoined={isJoined}
    format={show}
    tickFormat={(value) => formatKpiAxis(value, kpi, locale, t.durationUnits)}
    label={t.outcomes.trend(kpi.label)}
    noData={t.outcomes.chartNoData}
  />
}
