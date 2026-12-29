import { useI18n } from '../i18n'
import './trends.css'
import { ChartFrame } from './ChartFrame'
import { centerOf, pathOf, positionOf } from './series'
import { Tip } from './Tip'
import { useDays } from './useDays'

export interface Line {
  key: string
  label: string
  color: string
  /** One value per day; `null` where there is nothing to say, which breaks the line. */
  values: readonly (number | null)[]
}

interface TrendChartProps {
  dates: readonly string[]
  lines: readonly Line[]
  max: number
  format: (value: number) => string
  /** The ticks of the axis, where room is short; the values in the tips are written with `format`. */
  tickFormat?: (value: number) => string
  label: string
  noData: string
  /** A value the lines are read against, drawn as a dashed line across the days with its words at the end. */
  mark?: { value: number; label: string } | undefined
  /** The lines go on over the days that have no value, for numbers that are read only now and then. */
  isJoined?: boolean
}

const lastIndexWithValue = (values: readonly (number | null)[]): number => values.findLastIndex((value) => value !== null)

/** Lines over days, with a marker on each line's last value and a crosshair that tells every line's value for the day. */
export function TrendChart({ dates, lines, max, format, tickFormat, label, noData, mark, isJoined }: TrendChartProps) {
  const { fmt } = useI18n()
  const days = useDays(dates.length)
  return (
    <ChartFrame max={max} format={tickFormat ?? format} dates={dates} label={label}>
      {mark === undefined ? null : <span className="ev-mark" style={{ bottom: `${Math.min(mark.value / max, 1) * 100}%` }}><span>{mark.label}</span></span>}
      <svg className="ev-lines" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
        {lines.map((line) => (
          <path key={line.key} className="ev-line" d={pathOf(line.values, max, isJoined)} style={{ stroke: line.color }} />
        ))}
      </svg>
      {lines.map((line) => {
        const index = lastIndexWithValue(line.values)
        const value = line.values[index]
        return value === null || value === undefined ? null : (
          <i key={line.key} className="ev-end" style={{ left: `${centerOf(index, dates.length)}%`, bottom: `${Math.min(value / max, 1) * 100}%`, background: line.color }} />
        )
      })}
      <div className="ev-cells" onKeyDown={days.onKeyDown}>
        {dates.map((date, index) => (
          <div key={date} className="ev-cell" {...days.itemProps(index)} aria-label={`${fmt.shortDate(date)}: ${lines.map((line) => `${line.label} ${valueText(line.values[index] ?? null, format, noData)}`).join(', ')}`}>
            <Tip title={fmt.shortDate(date)} position={positionOf(index, dates.length)} rows={lines.map((line) => ({ key: line.key, label: line.label, color: line.color, value: valueText(line.values[index] ?? null, format, noData) }))} />
          </div>
        ))}
      </div>
    </ChartFrame>
  )
}

const valueText = (value: number | null, format: (value: number) => string, noData: string): string => (value === null ? noData : format(value))
