import type { Kpi } from '../../../../../../../bindings/Kpi'
import { useI18n } from '@/i18n'
import { IconButton } from '@/icons/IconButton'
import { Button } from '@/shared/ui/button'
import { formatKpiValue } from './format'
import type { Numbers } from './GoalCard'
import { KpiTrend } from './KpiTrend'
import { TargetFailure, TargetFields } from './TargetFields'
import { valueUnit } from './targetForm'
import { startDayOf } from './targetStart'
import { useTargetDraft } from './useTargetDraft'
import type { TargetSend } from './useTargetRequest'
import '@/i18n/areas/durationUnits'
import '@/i18n/areas/unitGoalAdd'
import '@/i18n/areas/unitTargetEditor'

/** How many days of a number's course stand over the fields: the days the tab reads. */
const DAYS = 90

interface Props {
  kpi: Kpi
  numbers: Numbers
  request: TargetSend
  onBack: () => void
}

/** The second step of a new target: the value the number should reach and by when, with the number's own course above them. */
export function NewTarget({ kpi, numbers, request, onBack }: Props) {
  const { t, locale } = useI18n()
  const text = t.unitGoalAdd
  const draft = useTargetDraft(kpi, undefined, startDayOf(new Date()))
  const series = numbers.state === 'ready' ? numbers.outcomes.series.find((one) => one.kpi.id === kpi.id) : undefined
  const last = series?.points.at(-1)
  const isDuration = kpi.unit === 'seconds'
  // A duration is typed with its units, so nothing but the direction follows it; the way it is typed is in the empty field.
  const unit = isDuration ? '' : valueUnit(kpi, t.unitTargetEditor.durationHint) ?? '' /* stand-in-ok(optional): a KPI with no unit has only the direction after its field */
  return (
    <form className="goal-new" onSubmit={(event) => { event.preventDefault(); if (draft.input !== undefined) request.send({ kind: 'set', input: draft.input }) }}>
      <div className="goal-new-head">
        <IconButton icon="back" label={text.back} onClick={onBack} disabled={request.isPending} />
        <h3>{kpi.label}</h3>
        {last === undefined || series === undefined ? null : <small>{text.now(formatKpiValue(last.value, series.kpi, locale, t.durationUnits))}</small>}
      </div>
      {series === undefined || series.points.length === 0 || numbers.state !== 'ready' ? null : <KpiTrend series={series} until={numbers.outcomes.until} days={DAYS} />}
      <div className="goal-new-fields">
        <TargetFields draft={draft} valueLabel={text.target} after={kpi.goodWhen === 'lower' ? text.atMost(unit) : text.atLeast(unit)}
          placeholder={isDuration ? t.unitTargetEditor.durationHint : undefined} isLocked={request.isLocked} isRequired />
      </div>
      <TargetFailure error={request.error} />
      <div className="goal-new-buttons">
        <Button type="submit" size="lg" disabled={request.isLocked || draft.input === undefined}>{text.save}</Button>
      </div>
    </form>
  )
}
