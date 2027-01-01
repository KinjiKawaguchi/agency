import type { Target } from '../../../../../../../bindings/Target'
import type { KpiInfo, TargetFigure } from '@/api/outcomesApi'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { AlertMark } from '@/shared/ui/alert-mark'
import { formatGoalDeadline, formatGoalChangeSize, formatGoalValue, isWrittenAsZero } from './format'
import { daysTo, reachOf } from './figureModel'
import { movementOf } from './movement'
import '@/i18n/areas/unitFigures'
import '@/i18n/areas/durationUnits'

/** Rounded down, so that a target not reached is never read as 100%; the small addition keeps 0.29 from reading as 28%. */
const percentOf = (share: number): number => Math.floor(share * 100 + 1e-9)

/** The days left are said from this many on. */
const NEAR_DAYS = 14

/** The unit's latest number and the target it is to reach; `Unknown` where the unit has no number of its own. */
export function FigureValues({ kpi, target, figure, children }: { kpi: KpiInfo; target: Target; figure: Pick<TargetFigure, 'latest'>; children?: React.ReactNode }) {
  const { t, locale } = useI18n()
  const show = (value: number) => formatGoalValue(value, kpi, locale, t.durationUnits)
  return (
    <p className="unit-goal-values">
      <strong>{figure.latest === undefined ? t.unitFigures.unknown : show(figure.latest.value)}</strong>
      <span className="unit-goal-arrow"><Icon name="back" /></span>
      <span>{show(Number(target.value))}</span>
      {children}
    </p>
  )
}

/** How far the number has come, where that is known, and what is left of the time. `above` is the target of the unit above. */
export function Way({ kpi, target, figure, today, above, onCard = false }: { kpi: KpiInfo; target: Target; figure: Pick<TargetFigure, 'first' | 'latest'>; today: string; onCard?: boolean; above?: string | undefined }) {
  const { t, fmt } = useI18n()
  const reach = reachOf(target, figure, kpi.goodWhen, today)
  const left = daysTo(target.by, today)
  const stand = reach?.isMet === true ? 'met' : reach?.isLate === true ? 'late' : undefined
  const deadline = t.unitFigures.until(formatGoalDeadline(target.by, fmt))
  return (
    <>
      {reach === undefined || (onCard && figure.first?.value === Number(target.value)) ? null : (
        <span className="unit-goal-gauge" role="img" aria-label={t.unitFigures.reach(percentOf(reach.share))} data-stand={stand}>
          <span style={{ width: `${reach.share * 100}%` }} />
        </span>
      )}
      <span className="unit-goal-when" data-stand={stand} title={stand === 'late' ? deadline : undefined}>
        {stand === 'met' ? <><Icon name="check" />{t.unitFigures.met}</> : null}
        {stand === 'late' ? <><AlertMark />{t.unitFigures.late(-left)}<time className="sr-only" dateTime={target.by}> {deadline}</time></> : null}
        {stand === undefined ? deadline : null}
        {stand === undefined && left >= 0 && left <= NEAR_DAYS ? t.unitFigures.left(left) : null}
        {above === undefined ? null : <span className="muted">{above}</span>}
      </span>
    </>
  )
}

/** How a number moved, better or worse only where the KPI says which way is better. */
export function Moved({ kpi, from, to }: { kpi: KpiInfo; from: number; to: number }) {
  const { t, locale } = useI18n()
  if (isWrittenAsZero(to - from, kpi, locale, t.durationUnits)) return <span className="muted">{t.unitFigures.same}</span>
  const { quality } = movementOf(from, to, kpi.goodWhen)
  return (
    <span className={`unit-goal-moved-by unit-goal-move${quality === undefined ? '' : ` is-${quality}`}`}>
      <span className="unit-goal-moved-mark" data-down={to < from || undefined}><Icon name="up" /></span>
      {formatGoalChangeSize(to - from, kpi, locale, t.durationUnits)}
      {quality === undefined ? null : <small>{t.unitFigures[quality]}</small>}
    </span>
  )
}
