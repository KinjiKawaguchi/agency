import { useState } from 'react'
import type { KpiSeries, Outcomes, TargetFigure } from '@/api/outcomesApi'
import { useI18n } from '@/i18n'
import { IconButton } from '@/icons/IconButton'
import { Info } from '@/shared/ui/info'
import { OnDemandPart } from '@/shared/lib/loading'
import { Loading, Skeleton } from '@/shared/Skeleton'
import type { Goal } from './goalModel'
import { KpiGap } from './KpiGap'
import { KpiNow } from './KpiNow'
import { KpiTrend } from './KpiTrend'
import { kpiNumbers } from './parts'
import { useShownTarget } from './shownTarget'
import { FigureValues, Moved, Way } from './figureParts'
import type { UnitStanding } from './useUnitFigures'
import { WorkEffects } from './WorkEffects'
import { formatGoalDeadline } from './format'
import '@/i18n/areas/unitFigures'
import '@/i18n/areas/unitGoal'
import '@/i18n/areas/unitTargetEditor'
import '@/i18n/areas/outcomes'
import '@/i18n/areas/unitPlugins'

/** What is known of the numbers: asked, answered (`keptFrom` is when, where they could not be read since), not the viewer's to read (said nowhere), or failed (said once, above). */
export type Numbers = { state: 'loading' } | { state: 'ready'; outcomes: Outcomes; keptFrom?: number | undefined } | { state: 'none' } | { state: 'failed' }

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

/** The unit the cards are of, its standing by its own numbers, and what the units are called. */
export interface CardUnit {
  unit: string
  standing: UnitStanding
  teamLabels: ReadonlyMap<string, string>
}

/**
 * A KPI of the unit: its target, the one of the unit above, and the course of its numbers. For the owner, whose numbers these are, the head line also opens the
 * numbers entered and enters one; for anyone else neither is there. `edit`, when given, is the owner's button that changes the unit's own target.
 * Where the node says where the unit stands by numbers of its own, a card of the unit's own target shows those and nothing of the whole org's. Elsewhere the numbers are
 * the whole org's, so how far the unit has come toward its target is not worked out from them. Only the org's one top unit (`isWholeOrg`) has those numbers for its own, and
 * there its target is a line across their course.
 */
export function GoalCard({ org, goal, numbers, of, isWholeOrg, edit }: { org: string; goal: Goal; numbers: Numbers; of: CardUnit; isWholeOrg: boolean; edit?: CardEdit | undefined }) {
  const { t } = useI18n()
  const { own } = goal
  const [numberTrigger, setNumberTrigger] = useState<HTMLButtonElement>()
  const [isOpen, setIsOpen] = useState(false)
  const owned = numbers.state === 'ready' ? ownedOf(numbers.outcomes, goal.kpi.id) : undefined
  const isByUnit = own !== undefined && of.standing.state !== 'none'
  const figure = isByUnit && of.standing.state === 'ready' ? of.standing.of(of.unit, goal.kpi.id) : undefined
  const orgs = isByUnit ? undefined : owned?.series
  const course = isWholeOrg && orgs !== undefined ? recorded(orgs) : figure
  const loading = numbers.state === 'loading' || (isByUnit && of.standing.state === 'loading')
  const historyLabel = (isOpen ? t.outcomes.history.hideFor : t.outcomes.history.showFor)(goal.kpi.label)
  return (
    <article className="unit-goal-kpi" aria-label={goal.kpi.label}>
      <div className="unit-goal-head">
        <h4>{goal.kpi.label}</h4>
        {owned === undefined ? null : (
          <>
            <IconButton icon="clock" label={historyLabel} aria-expanded={isOpen} onPointerEnter={warm} onFocus={warm} onClick={() => setIsOpen(!isOpen)} />
            <IconButton icon="add" label={t.outcomes.enter.open} aria-haspopup="dialog" aria-expanded={numberTrigger !== undefined} onPointerEnter={warm} onFocus={warm}
              onClick={(event) => setNumberTrigger(event.currentTarget)} />
          </>
        )}
        {edit === undefined ? null : <IconButton icon="edit" label={t.unitTargetEditor.editTargetFor(goal.kpi.label)} disabled={edit.isDisabled} aria-describedby={edit.describedBy} onClick={edit.onEdit} />}
      </div>
      {own !== undefined && course !== undefined && owned !== undefined ? (
        <TargetCourse showDateInfo={figure !== undefined} goal={goal} own={own} figure={course} today={owned.today} />
      ) : (
        <SeparateNumbers goal={goal} orgs={orgs} isWholeOrg={isWholeOrg} loading={loading} />
      )}
      {owned !== undefined && numberTrigger !== undefined ? (
        <OnDemandPart source={kpiNumbers} shape={<EnterShape />}>
          {({ EnterLine }) => <EnterLine org={org} kpi={owned.series.kpi} today={owned.today} anchor={numberTrigger} onClose={() => setNumberTrigger(undefined)} />}
        </OnDemandPart>
      ) : null}
      {owned !== undefined && isOpen ? (
        <OnDemandPart source={kpiNumbers} shape={<Loading quiet><Skeleton /></Loading>}>
          {({ History }) => <History org={org} kpi={owned.series.kpi} />}
        </OnDemandPart>
      ) : null}
      {figure === undefined ? null : <WorkEffects kpi={goal.kpi} works={figure.work} teamLabels={of.teamLabels} />}
    </article>
  )
}

type Course = Pick<TargetFigure, 'first' | 'latest' | 'points' | 'unread' | 'uncounted'>

/** Only the sole root can use the organization's points as its own. The baseline predates the chart. */
function recorded(series: KpiSeries): Course | undefined {
  const first = series.points[0]
  const latest = series.points.at(-1)
  return first === undefined || latest === undefined ? undefined : { ...series, first, latest }
}

function SeparateNumbers({ goal, orgs, isWholeOrg, loading }: { goal: Goal; orgs: KpiSeries | undefined; isWholeOrg: boolean; loading: boolean }) {
  const { t, fmt } = useI18n()
  const { own, above } = goal
  const show = useShownTarget(goal.kpi)
  return (
    <>
      <div className="unit-goal-now">
        {own === undefined ? <p className="muted">{t.unitGoal.noTarget}</p> : <p className="unit-goal-target">{t.unitGoal.target(show(own.value), formatGoalDeadline(own.by, fmt))}</p>}
        {above === undefined ? null : <p className="muted">{t.unitGoal.above(above.unit.label, show(above.target.value), formatGoalDeadline(above.target.by, fmt))}</p>}
        {loading ? <div aria-busy="true" className="unit-goal-course"><Skeleton kind="title" /><Skeleton kind="box" /></div> : null}
        {orgs === undefined ? null : (
          <div className="unit-goal-course">
            {isWholeOrg ? null : <p className="muted">{t.unitGoal.wholeOrg}</p>}
            <KpiNow series={orgs} withChart />
          </div>
        )}
      </div>
      {orgs === undefined || orgs.points.length === 0 ? null : <div className="unit-goal-trend"><KpiTrend series={orgs} /></div>}
    </>
  )
}

/** A unit's own target with the readings that belong to it. */
function TargetCourse({ goal, own, figure, today, showDateInfo }: { goal: Goal; own: NonNullable<Goal['own']>; figure: Course; today: string; showDateInfo: boolean }) {
  const { t, fmt } = useI18n()
  const show = useShownTarget(goal.kpi)
  const { first, latest, points } = figure
  const { above } = goal
  return (
    <>
      <div className="unit-goal-now">
        <FigureValues kpi={goal.kpi} target={own} figure={figure}>
          {!showDateInfo || latest === undefined || points.length === 0 ? null : <Info label={t.unitFigures.workAboutLabel(goal.kpi.label)}>{t.outcomes.lastNumberIn(fmt.shortDate(latest.date))}</Info>}
        </FigureValues>
        <Way onCard kpi={goal.kpi} target={own} figure={figure} today={today} above={above === undefined ? undefined : t.unitFigures.aboveTarget(above.unit.label, show(above.target.value))} />
        {first === undefined || latest === undefined || first.date === latest.date ? (
          goal.kpi.goodWhen === undefined ? null : <p className="muted kpi-good">{goal.kpi.goodWhen === 'higher' ? t.outcomes.higher : t.outcomes.lower}</p>
        ) : (
          <p className="unit-goal-since"><Moved kpi={goal.kpi} from={first.value} to={latest.value} /><small className="muted">{t.unitFigures.since(fmt.shortDate(first.date))}</small></p>
        )}
        {latest === undefined || points.length > 0 ? null : <p className="muted">{t.outcomes.lastNumberIn(fmt.shortDate(latest.date))}</p>}
        <KpiGap series={figure} words={t.unitPlugins.panel} />
      </div>
      {points.length === 0 ? null : <div className="unit-goal-trend"><KpiTrend series={{ kpi: goal.kpi, points }} target={Number(own.value)} /></div>}
    </>
  )
}

/** The owner's numbers of this KPI, when they have answered with it: what is entered is checked and shown in its unit, on the node's today unless changed. */
function ownedOf(outcomes: Outcomes, kpi: string): { series: KpiSeries; today: string } | undefined {
  const series = outcomes.series.find((one) => one.kpi.id === kpi)
  return series === undefined ? undefined : { series, today: outcomes.until }
}
