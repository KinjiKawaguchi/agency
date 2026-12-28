import type { Target } from '../../../../../../../bindings/Target'
import type { KpiInfo, TargetFigure } from '@/api/outcomesApi'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { formatKpiChangeSize, formatKpiValue, isWrittenAsZero } from './format'
import { daysTo, reachOf } from './figureModel'
import { movementOf } from './movement'
import '@/i18n/areas/unitFigures'
import '@/i18n/areas/durationUnits'

/** The days left are said from this many on. */
const NEAR_DAYS = 14

/** The unit's latest number and the target it is to reach; `Unknown` where the unit has no number of its own. */
export function FigureValues({ kpi, target, figure }: { kpi: KpiInfo; target: Target; figure: TargetFigure }) {
  const { t, locale } = useI18n()
  const show = (value: number) => formatKpiValue(value, kpi, locale, t.durationUnits)
  return (
    <p className="unit-goal-values">
      <strong>{figure.latest === undefined ? t.unitFigures.unknown : show(figure.latest.value)}</strong>
      <span className="unit-goal-arrow"><Icon name="back" /></span>
      <span>{show(Number(target.value))}</span>
    </p>
  )
}

/** How far the number has come, where that is known, and what is left of the time. `above` is the target of the unit above. */
export function Way({ kpi, target, figure, today, above }: { kpi: KpiInfo; target: Target; figure: TargetFigure; today: string; above?: string | undefined }) {
  const { t, fmt } = useI18n()
  const reach = reachOf(target, figure, kpi.goodWhen, today)
  const left = daysTo(target.by, today)
  const stand = reach?.isMet === true ? 'met' : reach?.isLate === true ? 'late' : undefined
  return (
    <>
      {reach === undefined ? null : (
        <span className="unit-goal-gauge" role="img" aria-label={t.unitFigures.reach(Math.round(reach.share * 100))} data-stand={stand}>
          <span style={{ width: `${reach.share * 100}%` }} />
        </span>
      )}
      <span className="unit-goal-when" data-stand={stand}>
        {stand === 'met' ? <><Icon name="check" />{t.unitFigures.met}</> : null}
        {stand === 'late' ? <><Icon name="clock" />{t.unitFigures.late(-left)}</> : null}
        {stand === undefined ? <>{t.unitFigures.until(fmt.calendarDate(target.by))}{left >= 0 && left <= NEAR_DAYS ? t.unitFigures.left(left) : ''}</> : null}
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
      {formatKpiChangeSize(to - from, kpi, locale, t.durationUnits)}
      {quality === undefined ? null : <small>{t.unitFigures[quality]}</small>}
    </span>
  )
}
