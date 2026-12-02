import './gauge.css'

/** A line inside a gauge that means something (a budget, a limit): where it is, and its name, which is written above it. */
interface GaugeLimit {
  at: number
  label: string
  /** Fill the used part beyond this limit with the warning colour. */
  caution?: boolean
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
  const filled = percentOf(value, end)
  const boundary = limit === undefined ? undefined : percentOf(limit.at, end)
  const alignment = boundary !== undefined && boundary < 30 ? 'left' : boundary !== undefined && boundary > 70 ? 'right' : 'center'
  return (
    <div className="gauge-box">
      {limit === undefined ? null : (
        <div className="gauge-top">
          <span className="gauge-limit-label" data-align={alignment} data-caution={limit.caution || undefined} style={{ left: `${percentOf(limit.at, end)}%` }}>
            {limit.label}
          </span>
        </div>
      )}
      <div className="gauge" role="meter" aria-label={label} aria-valuemin={0} aria-valuemax={Math.max(1, end)} aria-valuenow={filled * Math.max(0, end) / 100}>
        <i style={{ width: `${filled}%` }} />
        {limit?.caution === true && boundary !== undefined && filled > boundary ? <span className="gauge-caution" style={{ left: `${boundary}%`, width: `${filled - boundary}%` }} /> : null}
        {limit === undefined ? null : <span className="limit" data-caution={limit.caution || undefined} style={{ left: `${percentOf(limit.at, end)}%` }} />}
      </div>
      <div className="gauge-ends">
        <span>{startLabel}</span>
        <span>{endLabel}</span>
      </div>
    </div>
  )
}
