import { useId, useState, type KeyboardEvent, type PointerEvent } from 'react'
import { BUCKET_BOUNDS_MS, type LatencySeries } from '@/api/metricsApi'
import { useI18n } from '@/i18n'
import { Info } from '@/shared/ui/info'
import { verdictOf, type Bound, type Verdict } from '../model/latency'
import { hasHours, trendFor, type HourPoint } from '../model/trend'
import { lengthOf, useTimes } from './useTimes'
import { VerdictMark } from './VerdictMark'
import '@/i18n/areas/latency'

const boundOf = ({ value }: HourPoint): Bound | undefined => (value.kind === 'none' ? undefined : value)

type Dot = readonly [x: number, y: number]

/** The line through the hours that had a call, a dot for one with none beside it, and the ground between the line and the limit. An hour without a call is a gap, not a 0. */
export function linesOf(points: readonly HourPoint[], y: (ms: number) => number, floor: number): { line: string; dots: string; area: string } {
  const runs = points.reduce<readonly (readonly Dot[])[]>(
    (all, point, at) => {
      const time = boundOf(point)
      return time === undefined ? [...all, []] : [...all.slice(0, -1), [...(all.at(-1) ?? [] /* stand-in-ok(index): there is always a last run, an accumulator of the code itself */), [at + 0.5, y(lengthOf(time))]]]
    },
    [[]],
  )
  const drawn = runs.filter((run) => run.length > 1)
  const path = (run: readonly Dot[]): string => run.map(([x, at], n) => `${n === 0 ? 'M' : 'L'}${x} ${at.toFixed(2)}`).join('')
  // A path that only begins is not drawn: the segment of no length gives it its round ends.
  const dots = runs.filter((run) => run.length === 1).map((run) => `${path(run)}h0`).join('')
  return { line: drawn.map(path).join(''), dots, area: drawn.map((run) => `${path(run)}L${run.at(-1)![0]} ${floor.toFixed(2)}L${run[0]![0]} ${floor.toFixed(2)}Z`).join('') }
}

const KEYS: Readonly<Record<string, (at: number, last: number) => number>> = {
  ArrowLeft: (at) => at - 1,
  ArrowRight: (at) => at + 1,
  Home: () => 0,
  End: (_, last) => last,
}

interface GroupTrendProps {
  name: string
  series: readonly LatencySeries[]
  hours: readonly number[]
  limitMs: number | undefined
}

/** Combine the buckets only for a chart that can be drawn. */
export function GroupTrend({ name, series, hours, limitMs }: GroupTrendProps) {
  const { points, isExact } = trendFor(series, hours)
  return hasHours(points) ? <HourTrend name={name} points={points} limitMs={limitMs} isExact={isExact} /> : null
}

interface HourTrendProps {
  name: string
  points: readonly HourPoint[]
  limitMs: number | undefined
  /** Whether a point is the group's own 95%, and not the slowest call's, which the group's is at most. */
  isExact: boolean
}

/** The 95% of each hour, with the limit as a line. Pointing at an hour reads it, and so do the arrow keys, for who does not see the picture. */
export function HourTrend({ name, points, limitMs, isExact }: HourTrendProps) {
  const { t, fmt } = useI18n()
  const text = t.latency
  const { ms, time, hour: hourOf } = useTimes()
  const clip = useId()
  const [at, setAt] = useState<number>()
  const last = points.length - 1
  const lengths = points.map(boundOf).filter((bound) => bound !== undefined).map(lengthOf)
  const most = Math.max(...(limitMs === undefined ? [] : [limitMs * 1.3]), ...lengths.map((one) => one * 1.08))
  const y = (value: number): number => 100 - (value / most) * 100
  // A point that is the slowest call's says nothing of the group against the limit, so no part of the line is red then.
  const edgeMs = limitMs === undefined || !isExact ? undefined : BUCKET_BOUNDS_MS.find((bound) => bound >= limitMs)
  // Just above the limit's own step: a time at the limit has not gone past it.
  const edge = edgeMs === undefined ? 0 : Math.max(0, y(edgeMs) - 1.5)
  const { line, dots, area } = linesOf(points, y, y(limitMs ?? 0 /* stand-in-ok(index): without a limit the ground is not drawn */))
  const verdict = (value: Bound | undefined): Verdict['kind'] | undefined => {
    const found = value === undefined || limitMs === undefined ? undefined : verdictOf(value, limitMs)?.kind
    return found === 'over' && !isExact ? 'undetermined' : found
  }
  const hour = (point: HourPoint): string => hourOf(point.at)
  const read = (point: HourPoint): string => {
    const value = boundOf(point)
    if (value === undefined) return text.hour([hour(point), text.noCalls])
    const says = verdict(value)
    return text.hour([hour(point), time(value), text.calls(fmt.integer(point.count)), ...(says === 'over' ? [text.isOver] : says === 'undetermined' ? [text.isUnclear] : [])])
  }
  const point = (event: PointerEvent<HTMLElement>): void => {
    const box = event.currentTarget.getBoundingClientRect()
    setAt(Math.min(last, Math.max(0, Math.floor(((event.clientX - box.left) / box.width) * points.length))))
  }
  const press = (event: KeyboardEvent): void => {
    const move = Object.hasOwn(KEYS, event.key) ? KEYS[event.key] : undefined
    if (move === undefined) return
    event.preventDefault()
    setAt((now) => Math.min(last, Math.max(0, move(now ?? last, last))))
  }
  const current = points[at ?? last]
  const shown = at === undefined ? undefined : points[at]
  const value = shown === undefined ? undefined : boundOf(shown)
  const x = at === undefined ? 0 : ((at + 0.5) / points.length) * 100
  if (current === undefined) return null
  return (
    <div className="latency-trend">
      <div className="latency-key">
        <span>
          {text.hours}
          {isExact ? null : <Info label={text.aboutHours}>{text.slowestHours}</Info>}
        </span>
        {limitMs === undefined ? null : (
          <span>
            <i />
            {text.limit(ms(limitMs))}
          </span>
        )}
      </div>
      <div
        className="latency-plot"
        role="slider"
        tabIndex={0}
        aria-label={text.hoursOf(name)}
        aria-valuemin={0}
        aria-valuemax={last}
        aria-valuenow={at ?? last}
        aria-valuetext={read(current)}
        onPointerMove={point}
        onPointerDown={point}
        onPointerLeave={() => setAt(undefined)}
        onBlur={() => setAt(undefined)}
        onKeyDown={press}
      >
        <svg viewBox={`0 0 ${points.length} 100`} preserveAspectRatio="none" aria-hidden="true">
          <defs>
            <clipPath id={`${clip}over`}>
              <rect width={points.length} height={edge} />
            </clipPath>
            <clipPath id={`${clip}under`}>
              <rect y={edge} width={points.length} height={100} />
            </clipPath>
          </defs>
          {edge === 0 ? null : <path className="latency-wash" d={area} clipPath={`url(#${clip}over)`} />}
          <path className="latency-line" d={line} clipPath={`url(#${clip}under)`} />
          <path className="latency-line latency-dots" d={dots} clipPath={`url(#${clip}under)`} />
          {edge === 0 ? null : (
            <>
              <path className="latency-line" data-over d={line} clipPath={`url(#${clip}over)`} />
              <path className="latency-line latency-dots" data-over d={dots} clipPath={`url(#${clip}over)`} />
            </>
          )}
        </svg>
        {limitMs === undefined ? null : <span className="latency-limit" style={{ top: `${y(limitMs)}%` }} />}
        {shown === undefined ? null : (
          <span className="latency-hair" style={{ left: `${x}%` }} aria-hidden="true">
            {value === undefined ? null : <i data-over={verdict(value) === 'over' || undefined} style={{ top: `${y(lengthOf(value))}%` }} />}
            <span className="latency-note" style={{ translate: `${-x}% 0` }}>
              <VerdictMark verdict={verdict(value)} isSaid={false} />
              <b>{value === undefined ? text.noCalls : time(value)}</b>
              <small>
                {hour(shown)}
                {value === undefined ? null : ` ${text.calls(fmt.integer(shown.count))}`}
              </small>
            </span>
          </span>
        )}
      </div>
      <div className="latency-times" aria-hidden="true">
        <span>{hour(points[0]!)}</span>
        <span>{hour(points[last]!)}</span>
      </div>
    </div>
  )
}
