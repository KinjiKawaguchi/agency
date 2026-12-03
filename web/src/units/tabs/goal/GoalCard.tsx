import type { Kpi } from '../../../../../bindings/Kpi'
import type { Outcomes } from '../../../api/outcomesApi'
import { useI18n } from '../../../i18n'
import { formatKpiValue } from '../../../outcomes/format'
import { Skeleton } from '../../../shared/Skeleton'
import { ResultsTrend } from '../results/ResultsTrend'
import type { Goal } from './goalModel'
import '../../../i18n/areas/unitGoal'
import '../../../i18n/areas/unitTargetEditor'
import '../../../i18n/areas/outcomes'
import '../../../i18n/areas/durationUnits'
import '../../../i18n/areas/unitResults'

/** What is known of the numbers: asked, answered, not the viewer's to read (said nowhere), or failed (said once, above). */
export type Numbers = { state: 'loading' } | { state: 'ready'; outcomes: Outcomes } | { state: 'none' } | { state: 'failed' }

/** A target's figure in its KPI's unit. The definition holds it as a decimal text of at most 21 digits; a screen shows it as a number, which is exact to about 15 significant digits and rounded after them. */
function useShownTarget(kpi: Kpi): (value: string) => string {
  const { t, locale } = useI18n()
  return (value) => formatKpiValue(Number(value), kpi, locale, t.durationUnits)
}

/** The owner's change of the unit's own target for this KPI: disabled while a change waits, and then it points at the line that says so. */
export interface CardEdit {
  isDisabled: boolean
  describedBy: string | undefined
  onEdit: () => void
}

export function GoalCard({ goal, numbers, edit }: { goal: Goal; numbers: Numbers; edit?: CardEdit | undefined }) {
  const { t, fmt } = useI18n()
  const show = useShownTarget(goal.kpi)
  const { own, above } = goal
  return (
    <article className="unit-goal-kpi" aria-label={goal.kpi.label}>
      <h4>{goal.kpi.label}</h4>
      {own === undefined ? <p className="muted">{t.unitGoal.noTarget}</p> : <p className="unit-goal-target">{t.unitGoal.target(show(own.value), fmt.calendarDate(own.by))}</p>}
      {edit === undefined ? null : <button type="button" className="btn unit-goal-edit" disabled={edit.isDisabled} aria-describedby={edit.describedBy} onClick={edit.onEdit}>{t.unitTargetEditor.editTarget}</button>}
      {above === undefined ? null : <p className="muted unit-goal-above">{t.unitGoal.above(above.unit.label, show(above.target.value), fmt.calendarDate(above.target.by))}</p>}
      <Course kpi={goal.kpi.id} numbers={numbers} />
    </article>
  )
}

/** The latest number and the course of the KPI, from the owner's numbers: a loading bar while they are read, and nothing when they are not the viewer's. */
function Course({ kpi, numbers }: { kpi: string; numbers: Numbers }) {
  const { t, locale, fmt } = useI18n()
  if (numbers.state === 'loading') return <div aria-busy="true" className="unit-goal-course"><Skeleton kind="title" /><Skeleton kind="box" /></div>
  if (numbers.state !== 'ready') return null
  const series = numbers.outcomes.series.find((one) => one.kpi.id === kpi)
  if (series === undefined) return null
  const latest = series.points.at(-1)
  if (latest === undefined) return <p className="muted">{t.unitResults.noNumber}</p>
  return (
    <div className="unit-goal-course">
      <p className="muted unit-goal-whole">{t.unitGoal.wholeOrg}</p>
      <p className="unit-goal-value">{formatKpiValue(latest.value, series.kpi, locale, t.durationUnits)}</p>
      <p className="muted unit-goal-date">{t.outcomes.lastNumberIn(fmt.shortDate(latest.date))}</p>
      <ResultsTrend series={series} until={numbers.outcomes.until} days={numbers.outcomes.days} />
    </div>
  )
}
