import type { FundingKind } from '../../../../../../bindings/FundingKind'
import type { UsageWindow } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Gauge } from '@/shared/Gauge'
import type { WindowForecast } from '../../../../../../bindings/WindowForecast'
import { reachesAt } from './forecast'
import './funding.css'
import '@/i18n/areas/costs'
import '@/i18n/areas/funding'
import '@/i18n/areas/unitBudget'

/** The same account as another source, as the node says it. */
export interface SameAccount {
  source: string
  node: string
}

interface CardProps {
  source: { id: string; label: string; kind: FundingKind; readAt?: string | undefined }
  /** The windows to draw, in the order to draw them: the card draws what it is given and no other. */
  windows: readonly UsageWindow[]
  now: number
  /** Where the node puts the line to watch, in percent: the tick is drawn only when the node gave one, which only the home node does. */
  threshold?: number | undefined
  same?: readonly SameAccount[] | undefined
  /** A source of another node: the reset has no time left said, as that node's clock is not ours. */
  isOtherNode?: boolean | undefined
  /** The status of each window and the sentence that says what it means (the settings' card): off where the pace fact alone says it. */
  hasVerdict?: boolean | undefined
}

interface PaceProps {
  reading: UsageWindow
  /** What the node said of where the window is going; none for a window it gave no forecast. */
  forecast: WindowForecast | undefined
  now: number
  threshold: number | undefined
}

/** The one fact of the pace: past the threshold, when it is reached, when the limit is, about what the reset brings, or that there is no pace yet. A window that is full says none. */
function PaceFact({ reading, forecast, now, threshold }: PaceProps) {
  const { t, fmt } = useI18n()
  if (threshold !== undefined && reading.utilization > threshold) return <span className="sub-fact is-amber">{t.funding.over(fmt.percent(threshold))}</span>
  const thresholdAt = threshold === undefined ? undefined : reachesAt(reading, threshold, now)
  if (threshold !== undefined && thresholdAt !== undefined) {
    return (
      <span className="sub-fact is-amber" title={t.funding.reachesThresholdTitle}>
        <Icon name="clock" />
        {t.funding.reachesThreshold(fmt.percent(threshold), fmt.dateTime(thresholdAt))}
      </span>
    )
  }
  if (forecast === undefined || reading.utilization >= 100) return null
  if (forecast.fullAt !== undefined) {
    return (
      <span className="sub-fact is-amber" title={t.funding.limitTitle}>
        <Icon name="clock" />
        {t.funding.reachesThreshold(fmt.percent(100), fmt.dateTime(forecast.fullAt))}
      </span>
    )
  }
  if (forecast.hasPace === undefined) return null
  return forecast.hasPace ? (
    <span className="sub-fact" title={t.funding.expectedTitle}>
      <Icon name="clock" />
      {t.funding.expected(fmt.percent(forecast.projectedAtReset))}
    </span>
  ) : (
    <span className="sub-fact" title={t.funding.noPaceTitle}>
      <Icon name="clock" />
      {t.funding.noPace}
    </span>
  )
}

/** When the window resets, with the time left; another node's clock is not ours, so its reset has no time left said. */
function ResetFact({ reading, now, isOtherNode }: Pick<WindowProps, 'reading' | 'now' | 'isOtherNode'>) {
  const { t, fmt } = useI18n()
  const when = fmt.dateTime(reading.resetsAt)
  const full = isOtherNode ? t.funding.resets(when) : t.funding.resetsIn(when, fmt.remaining(reading.resetsAt))
  const short = Date.parse(reading.resetsAt) - now < 86_400_000 ? fmt.clock(reading.resetsAt) : when
  const shown = t.funding.resets(short)
  if (shown === full) return <span className="sub-fact sub-reset">{full}</span>
  return (
    <span className="sub-fact sub-reset" title={full}>
      <span aria-hidden="true">{shown}</span>
      <span className="sr-only">{full}</span>
    </span>
  )
}

interface WindowProps {
  reading: UsageWindow
  now: number
  threshold: number | undefined
  isOtherNode: boolean
  hasVerdict: boolean
}

/** What stands under a window's bar: the facts of its pace and reset, or why there is no forecast. A window of no length has no pace to tell, and keeps its reset. */
function WindowFacts({ reading, now, threshold, isOtherNode, hasVerdict }: WindowProps) {
  const { t } = useI18n()
  const forecast = reading.forecast
  const isReset = Date.parse(reading.resetsAt) <= now
  if (isReset) {
    return (
      <p className="sub-facts">
        <span>{t.costs.stale(t.costs.windows[reading.name])}</span>
      </p>
    )
  }
  return (
    <>
      <p className="sub-facts">
        <PaceFact reading={reading} forecast={forecast} now={now} threshold={threshold} />
        <ResetFact reading={reading} now={now} isOtherNode={isOtherNode} />
      </p>
      {hasVerdict && forecast !== undefined ? <p className="sub-verdict">{t.costs.verdicts[forecast.status]}</p> : null}
    </>
  )
}

/** Whether the node sees the window used up before it resets. */
const isRunningOut = ({ reading, now }: WindowProps): boolean => reading.forecast?.fullAt !== undefined && Date.parse(reading.resetsAt) > now

/** One window: its name and use, the bar with the threshold, and the facts under it. The pace and the status are the node's: a window it gave no forecast for has none drawn. */
function WindowBlock(props: WindowProps) {
  const { t, fmt } = useI18n()
  const { reading, threshold, hasVerdict } = props
  const used = fmt.percent(reading.utilization)
  const forecast = reading.forecast
  return (
    <div className="sub-window" data-stand={isRunningOut(props) ? 'warning' : undefined}>
      <div className="sub-top">
        <b>{t.costs.windows[reading.name]}</b>
        <span className="sub-pct">{used}</span>
        {hasVerdict && forecast !== undefined ? <span className={`sub-tag tag-${forecast.status}`}>{t.costs.statuses[forecast.status]}</span> : null}
      </div>
      <Gauge
        label={threshold === undefined ? t.unitBudget.usageLabel(used) : t.unitBudget.thresholdLabel(used, fmt.percent(threshold))}
        value={reading.utilization}
        end={100}
        startLabel="0%"
        endLabel={t.unitBudget.allowance}
        {...(threshold === undefined ? {} : { limit: { at: threshold, label: t.unitBudget.threshold(fmt.percent(threshold)), caution: true } })}
      />
      <WindowFacts {...props} />
    </div>
  )
}

/**
 * A subscription: its name and kind, one bar for each window it is given with a tick where the node says to watch, and one line of facts under each bar. It says nothing of a window it was not
 * given, and draws no number the node did not give.
 */
export function SubscriptionCard({ source, windows, now, threshold, same, isOtherNode, hasVerdict }: CardProps) {
  const { t, fmt } = useI18n()
  return (
    <div className="sub-card">
      <header className="sub-head">
        <h3>{source.label}</h3>
        <span className="sub-kind">{t.costs.kinds[source.kind]}</span>
      </header>
      {windows.length === 0 ? <p className="sub-quiet">{t.costs.unknownUsage}</p> : windows.map((reading) => <WindowBlock key={reading.name} reading={reading} now={now} threshold={reading.name === 'sevenDay' ? threshold : undefined} isOtherNode={isOtherNode === true} hasVerdict={hasVerdict === true} />)}
      {same === undefined || same.length === 0 ? null : (
        <p className="sub-facts">
          {same.map((one) => (
            <span key={`${one.node}/${one.source}`} className="sub-fact" title={t.funding.sameTitle}>
              <Icon name="link" />
              {t.funding.same(one.source, one.node)}
            </span>
          ))}
        </p>
      )}
      {hasVerdict === true && source.readAt !== undefined ? <p className="sub-quiet">{t.costs.readAt(fmt.dateTime(source.readAt))}</p> : null}
    </div>
  )
}
