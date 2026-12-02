import './gauge.css'

/** A line inside a gauge that means something (a budget, a limit): where it is, and its name, which is written above it. */
interface GaugeLimit {
  at: number
  label: string
}

interface GaugeProps {
  /** What the gauge measures, for a screen reader. */
  label: string
  value: number
  /** The value at the right edge of the frame: the whole the gauge shows. */
  end: number
  /** The words under the left edge (where 0 is) and the right edge, which names the whole ("100%", "Budget $40"). */
  startLabel: string
  endLabel: string
  limit?: GaugeLimit
}

const percentOf = (value: number, end: number): number => (!Number.isFinite(value) || !Number.isFinite(end) || end <= 0 ? 0 : Math.min(100, Math.max(0, (value / end) * 100)))

/**
 * A bar that always shows its whole: a framed track from 0 to a named end with a tick at each quarter, the fill inside it, and a line, named above it,
 * where a limit is. A value past the end fills the frame and no more.
 */
export function Gauge({ label, value, end, startLabel, endLabel, limit }: GaugeProps) {
  return (
    <div className="gauge-box">
      {limit === undefined ? null : (
        <div className="gauge-top">
          <span className="gauge-limit-label" style={{ left: `${percentOf(limit.at, end)}%` }}>
            {limit.label}
          </span>
        </div>
      )}
      <div className="gauge" role="meter" aria-label={label} aria-valuemin={0} aria-valuemax={end} aria-valuenow={value}>
        <i style={{ width: `${percentOf(value, end)}%` }} />
        {limit === undefined ? null : <span className="limit" style={{ left: `${percentOf(limit.at, end)}%` }} />}
      </div>
      <div className="gauge-ends">
        <span>{startLabel}</span>
        <span>{endLabel}</span>
      </div>
    </div>
  )
}
