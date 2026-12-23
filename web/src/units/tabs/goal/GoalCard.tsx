import { useState } from 'react'
import type { KpiSeries, Outcomes } from '../../../api/outcomesApi'
import { useI18n } from '../../../i18n'
import { IconButton } from '../../../icons/IconButton'
import { formatKpiValue } from '../results/format'
import { Skeleton } from '../../../shared/Skeleton'
import { ResultsTrend } from '../results/ResultsTrend'
import type { Goal } from './goalModel'
import { EnterLine, History } from './KpiNumbers'
import { useShownTarget } from './shownTarget'
import '../../../i18n/areas/unitGoal'
import '../../../i18n/areas/unitTargetEditor'
import '../../../i18n/areas/outcomes'
import '../../../i18n/areas/durationUnits'
import '../../../i18n/areas/unitResults'
import '../../../i18n/areas/unitPlugins'

/** What is known of the numbers: asked, answered, not the viewer's to read (said nowhere), or failed (said once, above). */
export type Numbers = { state: 'loading' } | { state: 'ready'; outcomes: Outcomes } | { state: 'none' } | { state: 'failed' }

/** The owner's change of the unit's own target for this KPI: disabled while a change waits, and then it points at the line that says so. */
export interface CardEdit {
  isDisabled: boolean
  describedBy: string | undefined
  onEdit: () => void
}

/**
 * A KPI of the unit: its target, the one of the unit above, and the course of its numbers. For the owner, whose numbers these are, the head line also folds open the
 * numbers entered (the chevron of every list row) and ends with the button that enters one; for anyone else neither is there. `edit`, when given, is the owner's button
 * that changes the unit's own target.
 */
export function GoalCard({ org, goal, numbers, edit }: { org: string; goal: Goal; numbers: Numbers; edit?: CardEdit | undefined }) {
  const { t, fmt } = useI18n()
  const show = useShownTarget(goal.kpi)
  const { own, above } = goal
  const [isEntering, setIsEntering] = useState(false)
  const [isOpen, setIsOpen] = useState(false)
  const owned = numbers.state === 'ready' ? ownedOf(numbers.outcomes, goal.kpi.id) : undefined
  const history = isOpen ? t.outcomes.history.hide : t.outcomes.history.show
  return (
    <article className="unit-goal-kpi" aria-label={goal.kpi.label}>
      {owned === undefined ? (
        <h4>{goal.kpi.label}</h4>
      ) : (
        <div className="unit-goal-head">
          <button type="button" className="unit-goal-chevron" aria-expanded={isOpen} title={history} aria-label={history} onClick={() => setIsOpen(!isOpen)}>
            <span aria-hidden="true">{isOpen ? '▾' : '▸'}</span>
          </button>
          <h4>{goal.kpi.label}</h4>
          <IconButton icon="add" label={t.outcomes.enter.open} aria-expanded={isEntering} onClick={() => setIsEntering(true)} />
        </div>
      )}
      {own === undefined ? <p className="muted">{t.unitGoal.noTarget}</p> : <p className="unit-goal-target">{t.unitGoal.target(show(own.value), fmt.calendarDate(own.by))}</p>}
      {edit === undefined ? null : <button type="button" className="btn unit-goal-edit" disabled={edit.isDisabled} aria-describedby={edit.describedBy} onClick={edit.onEdit}>{t.unitTargetEditor.editTarget}</button>}
      {above === undefined ? null : <p className="muted unit-goal-above">{t.unitGoal.above(above.unit.label, show(above.target.value), fmt.calendarDate(above.target.by))}</p>}
      <Course kpi={goal.kpi.id} numbers={numbers} />
      {owned === undefined ? null : (
        <>
          {isEntering ? <EnterLine org={org} kpi={owned.series.kpi} today={owned.today} onClose={() => setIsEntering(false)} /> : null}
          {isOpen ? <History org={org} kpi={owned.series.kpi} /> : null}
        </>
      )}
    </article>
  )
}

/** The owner's numbers of this KPI, when they have answered with it: what is entered is checked and shown in its unit, on the node's today unless changed. */
function ownedOf(outcomes: Outcomes, kpi: string): { series: KpiSeries; today: string } | undefined {
  const series = outcomes.series.find((one) => one.kpi.id === kpi)
  return series === undefined ? undefined : { series, today: outcomes.until }
}

/** The latest number and the course of the KPI, from the owner's numbers: a loading bar while they are read, and nothing when they are not the viewer's. */
function Course({ kpi, numbers }: { kpi: string; numbers: Numbers }) {
  const { t, locale, fmt } = useI18n()
  if (numbers.state === 'loading') return <div aria-busy="true" className="unit-goal-course"><Skeleton kind="title" /><Skeleton kind="box" /></div>
  if (numbers.state !== 'ready') return null
  const series = numbers.outcomes.series.find((one) => one.kpi.id === kpi)
  if (series === undefined) return null
  const latest = series.points.at(-1)
  const unread = series.unread ? <p className="muted">{t.unitPlugins.panel.kind}: {t.unitPlugins.panel.unread}</p> : null
  if (latest === undefined) return <>{unread}<p className="muted">{t.unitResults.noNumber}</p></>
  return (
    <div className="unit-goal-course">
      {unread}
      <p className="muted unit-goal-whole">{t.unitGoal.wholeOrg}</p>
      <p className="unit-goal-value">{formatKpiValue(latest.value, series.kpi, locale, t.durationUnits)}</p>
      <p className="muted unit-goal-date">{t.outcomes.lastNumberIn(fmt.shortDate(latest.date))}</p>
      <ResultsTrend series={series} until={numbers.outcomes.until} days={numbers.outcomes.days} />
    </div>
  )
}
