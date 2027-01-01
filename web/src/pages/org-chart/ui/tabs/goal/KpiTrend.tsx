import { useState, type PointerEvent } from 'react'
import type { KpiSeries } from '@/api/outcomesApi'
import { useI18n } from '@/i18n'
import { useDays } from '../../../model/trends/useDays'
import { formatGoalValue } from './format'
import { axisOf, monthsBetween, nearestTo, shareOf } from './trendModel'
import '@/i18n/areas/outcomes'
import '@/i18n/areas/durationUnits'
import '@/i18n/areas/kpiTrend'
import './kpiTrend.css'

/**
 * The course of a KPI's numbers over the days they are of. A line joins the numbers there are: a day without one has no point, and is not told as one. The target, where it is
 * given, is a dashed line across. Pointing at the plot, or an arrow key in it, tells the number of the nearest day.
 */
export function KpiTrend({ series, target }: { series: Pick<KpiSeries, 'kpi' | 'points'>; target?: number | undefined }) {
  const { t, locale, fmt } = useI18n()
  const { kpi, points } = series
  const [told, setTold] = useState<number>()
  const days = useDays(points.length)
  const [first, last] = [points[0], points.at(-1)]
  if (first === undefined || last === undefined) return null

  const show = (value: number): string => formatGoalValue(value, kpi, locale, t.durationUnits)
  const { ticks, format } = axisOf([...points.map((point) => point.value), ...(target === undefined ? [] : [target])], kpi, locale, t.durationUnits)
  const [bottom, top] = [Math.min(...ticks), Math.max(...ticks)]
  const down = (value: number): number => 100 - ((value - bottom) / (top - bottom)) * 100
  const across = points.map((point) => shareOf(point.date, first.date, last.date))
  const line = points.map((point, index) => `${index === 0 ? 'M' : 'L'}${across[index]?.toFixed(2)} ${down(point.value).toFixed(2)}`).join('')
  const shown = (told === undefined ? undefined : points[told]) ?? last
  const at = shareOf(shown.date, first.date, last.date)

  const point = (event: PointerEvent<HTMLElement>): void => {
    const plot = event.currentTarget.getBoundingClientRect()
    setTold(nearestTo(((event.clientX - plot.left) / plot.width) * 100, across))
  }
  return (
    <div className="kpi-trend">
      <div className="kpi-trend-ticks" data-longest={longestOf(ticks.map(format))} aria-hidden="true">
        {ticks.map((tick) => <span key={tick} style={{ top: `${down(tick)}%` }}>{format(tick)}</span>)}
      </div>
      <div className="kpi-trend-plot" role="group" aria-label={t.outcomes.trend(kpi.label)} onPointerMove={point} onPointerDown={point} onPointerLeave={() => setTold(undefined)} onKeyDown={days.onKeyDown}>
        {ticks.map((tick) => <i key={tick} className="kpi-trend-rule" style={{ top: `${down(tick)}%` }} />)}
        <svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
          <path className="kpi-trend-area" d={`${line}L100 100L${across[0]?.toFixed(2)} 100Z`} />
          {target === undefined ? null : <path className="kpi-trend-target" d={`M0 ${down(target).toFixed(2)}H100`} />}
          <path className="kpi-trend-line" d={line} />
        </svg>
        {target === undefined ? null : <span className="kpi-trend-name" style={{ top: `${down(target)}%` }}>{t.kpiTrend.target(show(target))}</span>}
        {told === undefined ? null : <i className="kpi-trend-at" style={{ left: `${at}%` }} />}
        <i className="kpi-trend-dot" style={{ left: `${at}%`, top: `${down(shown.value)}%` }} />
        {points.map((one, index) => (
          <span key={one.date} className="kpi-trend-day" role="img" aria-label={`${fmt.shortDate(one.date)}: ${show(one.value)}`} style={{ left: `${across[index]}%` }} {...days.itemProps(index)} onFocus={() => { days.itemProps(index).onFocus(); setTold(index) }} onBlur={() => setTold(undefined)} />
        ))}
        {told === undefined ? null : <TrendTip left={at} top={down(shown.value)} value={show(shown.value)} date={fmt.shortDate(shown.date)} />}
        <DateMarks first={first.date} last={last.date} />
      </div>
    </div>
  )
}

/** The text that takes the most room, by its characters. */
const longestOf = (texts: readonly string[]): string | undefined => texts.toSorted((one, other) => other.length - one.length)[0]

function TrendTip({ left, top, value, date }: { left: number; top: number; value: string; date: string }) {
  return (
    <span className="kpi-trend-tip" aria-hidden="true" style={{ left: `clamp(56px, ${left}%, calc(100% - 56px))`, top: `${top}%` }}>
      <b>{value}</b>
      <small>{date}</small>
    </span>
  )
}

function DateMarks({ first, last }: { first: string; last: string }) {
  const { locale, fmt } = useI18n()
  return (
    <div className="kpi-trend-dates" aria-hidden="true">
      {marksOf(first, last, locale, fmt.shortDate).map(({ date, text }) => {
        const left = shareOf(date, first, last)
        return <small key={date} style={{ left: `${left}%`, translate: `-${left}%` }}>{text}</small>
      })}
    </div>
  )
}

/** What is written under the course: the months that begin on the way, or the first and the last day where none does. */
function marksOf(first: string, last: string, locale: string, shortDate: (date: string) => string): ReadonlyArray<{ date: string; text: string }> {
  const months = monthsBetween(first, last)
  if (months.length === 0) return [...new Set([first, last])].map((date) => ({ date, text: shortDate(date) }))
  const month = new Intl.DateTimeFormat(locale, { month: 'short', timeZone: 'UTC' })
  return months.map((date) => ({ date, text: month.format(Date.parse(`${date}T00:00:00Z`)) }))
}
