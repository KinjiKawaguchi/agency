import type { FundingKind } from '../../../bindings/FundingKind'
import type { UsageWindow } from '../api/clientApi'
import { useI18n } from '../i18n'
import { Icon } from '../icons/Icon'
import { Gauge } from '../shared/Gauge'
import { forecastWindow, reachesAt } from './forecast'
import './funding.css'
import '../i18n/areas/costs'
import '../i18n/areas/funding'
import '../i18n/areas/unitBudget'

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

/** One window: its name and use, the bar with the threshold, and one line of facts under it: the pace, the reset and, for the first window, nothing more. */
function WindowBlock({ reading, now, threshold, isOtherNode, hasVerdict }: { reading: UsageWindow; now: number; threshold: number | undefined; isOtherNode: boolean; hasVerdict: boolean }) {
  const { t, fmt } = useI18n()
  const label = t.costs.windows[reading.name]
  const used = fmt.percent(reading.utilization)
  const forecast = forecastWindow(reading, now)
  // The percents the pace is told against: only where the node gave a threshold.
  const passed = threshold !== undefined && reading.utilization > threshold ? threshold : undefined
  const reaches = threshold === undefined || passed !== undefined ? undefined : { percent: threshold, at: reachesAt(reading, threshold, now) }
  return (
    <div className="sub-window">
      <div className="sub-top">
        <b>{label}</b>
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
      {forecast === undefined ? (
        <p className="sub-facts">
          <span>{t.costs.stale(label)}</span>
        </p>
      ) : (
        <p className="sub-facts">
          {passed !== undefined ? (
            <span className="sub-fact is-amber">{t.funding.over(fmt.percent(passed))}</span>
          ) : reaches?.at !== undefined ? (
            <span className="sub-fact is-amber" title={t.funding.reachesThresholdTitle}>
              <Icon name="clock" />
              {t.funding.reachesThreshold(fmt.percent(reaches.percent), fmt.dateTime(reaches.at))}
            </span>
          ) : forecast.hasPace ? (
            <span className="sub-fact" title={t.funding.expectedTitle}>
              <Icon name="clock" />
              {t.funding.expected(fmt.percent(forecast.projectedAtReset))}
            </span>
          ) : (
            <span className="sub-fact" title={t.funding.noPaceTitle}>
              <Icon name="clock" />
              {t.funding.noPace}
            </span>
          )}
          <span className="sub-fact">{isOtherNode ? t.funding.resets(fmt.dateTime(reading.resetsAt)) : t.funding.resetsIn(fmt.dateTime(reading.resetsAt), fmt.remaining(reading.resetsAt))}</span>
        </p>
      )}
      {hasVerdict && forecast !== undefined ? <p className="sub-verdict">{t.costs.verdicts[forecast.status]}</p> : null}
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
      {windows.length === 0 ? <p className="sub-quiet">{t.costs.unknownUsage}</p> : windows.map((reading) => <WindowBlock key={reading.name} reading={reading} now={now} threshold={threshold} isOtherNode={isOtherNode === true} hasVerdict={hasVerdict === true} />)}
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
