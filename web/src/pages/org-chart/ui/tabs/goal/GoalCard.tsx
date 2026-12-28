import { useState } from 'react'
import type { KpiSeries, Outcomes } from '@/api/outcomesApi'
import { useI18n } from '@/i18n'
import { IconButton } from '@/icons/IconButton'
import { OnDemandPart } from '@/shared/lib/loading'
import { Loading, Skeleton } from '@/shared/Skeleton'
import type { Goal } from './goalModel'
import { KpiNow } from './KpiNow'
import { KpiTrend } from './KpiTrend'
import { kpiNumbers } from './parts'
import { useShownTarget } from './shownTarget'
import '@/i18n/areas/unitGoal'
import '@/i18n/areas/unitTargetEditor'
import '@/i18n/areas/outcomes'

/** What is known of the numbers: asked, answered, not the viewer's to read (said nowhere), or failed (said once, above). */
export type Numbers = { state: 'loading' } | { state: 'ready'; outcomes: Outcomes } | { state: 'none' } | { state: 'failed' }

/** The owner's change of the unit's own target for this KPI: disabled while a change waits, and then it points at the line that says so. */
export interface CardEdit {
  isDisabled: boolean
  describedBy: string | undefined
  onEdit: () => void
}

/** Asks for what the two buttons open ahead of the press. That it did not come is told only once one is pressed. */
const warm = (): void => void kpiNumbers.load().catch(() => undefined)

/** The place of the line that enters a number while its files come: its two fields, and the room of its two buttons. */
function EnterShape() {
  return (
    <Loading quiet>
      <div className="unit-goal-enter-line unit-goal-enter-shape">
        <Skeleton />
        <Skeleton kind="short" />
      </div>
    </Loading>
  )
}

/**
 * A KPI of the unit: its target, the one of the unit above, and the course of its numbers. For the owner, whose numbers these are, the head line also opens the
 * numbers entered and enters one; for anyone else neither is there. `edit`, when given, is the owner's button that changes the unit's own target.
 * The numbers are the whole org's, so how far the unit has come toward its target is not worked out from them.
 */
export function GoalCard({ org, goal, numbers, edit }: { org: string; goal: Goal; numbers: Numbers; edit?: CardEdit | undefined }) {
  const { t, fmt } = useI18n()
  const show = useShownTarget(goal.kpi)
  const { own, above } = goal
  const [isEntering, setIsEntering] = useState(false)
  const [isOpen, setIsOpen] = useState(false)
  const owned = numbers.state === 'ready' ? ownedOf(numbers.outcomes, goal.kpi.id) : undefined
  return (
    <article className="unit-goal-kpi" aria-label={goal.kpi.label}>
      <div className="unit-goal-head">
        <h4>{goal.kpi.label}</h4>
        {owned === undefined ? null : (
          <>
            <IconButton icon="clock" label={isOpen ? t.outcomes.history.hide : t.outcomes.history.show} aria-expanded={isOpen} onPointerEnter={warm} onFocus={warm} onClick={() => setIsOpen(!isOpen)} />
            <IconButton icon="add" label={t.outcomes.enter.open} aria-expanded={isEntering} onPointerEnter={warm} onFocus={warm} onClick={() => setIsEntering(true)} />
          </>
        )}
        {edit === undefined ? null : <IconButton icon="edit" label={t.unitTargetEditor.editTarget} disabled={edit.isDisabled} aria-describedby={edit.describedBy} onClick={edit.onEdit} />}
      </div>
      <div className="unit-goal-now">
        {own === undefined ? <p className="muted">{t.unitGoal.noTarget}</p> : <p className="unit-goal-target">{t.unitGoal.target(show(own.value), fmt.calendarDate(own.by))}</p>}
        {above === undefined ? null : <p className="muted">{t.unitGoal.above(above.unit.label, show(above.target.value), fmt.calendarDate(above.target.by))}</p>}
        {numbers.state === 'loading' ? <div aria-busy="true" className="unit-goal-course"><Skeleton kind="title" /><Skeleton kind="box" /></div> : null}
        {owned === undefined ? null : (
          <div className="unit-goal-course">
            <p className="muted">{t.unitGoal.wholeOrg}</p>
            <KpiNow series={owned.series} />
          </div>
        )}
      </div>
      {owned === undefined || owned.series.points.length === 0 ? null : <div className="unit-goal-trend"><KpiTrend series={owned.series} until={owned.today} days={owned.days} /></div>}
      {owned !== undefined && isEntering ? (
        <OnDemandPart source={kpiNumbers} shape={<EnterShape />}>
          {({ EnterLine }) => <EnterLine org={org} kpi={owned.series.kpi} today={owned.today} onClose={() => setIsEntering(false)} />}
        </OnDemandPart>
      ) : null}
      {owned !== undefined && isOpen ? (
        <OnDemandPart source={kpiNumbers} shape={<Loading quiet><Skeleton /></Loading>}>
          {({ History }) => <History org={org} kpi={owned.series.kpi} />}
        </OnDemandPart>
      ) : null}
    </article>
  )
}

/** The owner's numbers of this KPI, when they have answered with it: what is entered is checked and shown in its unit, on the node's today unless changed. */
function ownedOf(outcomes: Outcomes, kpi: string): { series: KpiSeries; today: string; days: number } | undefined {
  const series = outcomes.series.find((one) => one.kpi.id === kpi)
  return series === undefined ? undefined : { series, today: outcomes.until, days: outcomes.days }
}
