import { lazy, Suspense, useState } from 'react'
import type { TabProps } from '..'
import { useApi } from '../../../api/context'
import type { Outcomes } from '../../../api/outcomesApi'
import { outcomesQuery } from '../../../api/queries'
import { useI18n } from '../../../i18n'
import { isNotTheOwner } from '../../../outcomes/useOutcomesAccess'
import { Loading, Skeleton } from '../../../shared/Skeleton'
import { errorOf, type Reading } from '../../../reading/reading'
import { useRead } from '../../../reading/useRead'
import { goalsOf } from './goalModel'
import { GoalCard, type CardEdit, type Numbers } from './GoalCard'
import type { Goal } from './goalModel'
import type { SheetMode } from './TargetSheet'
import { heldLineId, TargetNotices } from './TargetNotices'
import { useTargetChanges } from './useTargetChanges'
import '../../../i18n/areas/unitGoal'
import '../../../i18n/areas/unitResults'
import '../../../i18n/areas/unitTargetEditor'
import '../../../theme/flat.css'
import './goal.css'
import './kpiNumbers.css'

const TargetSheet = lazy(() => import('./TargetSheet'))

/** How many days of a KPI's numbers the course draws: the Results tab's. */
const DAYS = 90

// Stryker disable next-line ObjectLiteral,StringLiteral: the card draws nothing for `none`, as for any state it does not know, so only the name tells it from a made-up one
const NONE: Numbers = { state: 'none' }

/** What the card draws of the numbers: the answer, a bar while it is read, nothing for a viewer the node refuses them to, and that they could not be read. */
function numbersOf(read: Reading<Outcomes>): Numbers {
  if (read.status === 'complete') return { state: 'ready', outcomes: read.value }
  if (read.status !== 'unreadable') return { state: 'loading' }
  return isNotTheOwner(errorOf(read.failures)) ? NONE : { state: 'failed' }
}

/**
 * The targets of a unit, and for the owner the course of each KPI's numbers beside them. The targets are in the signed definition, so every reader sees them;
 * the numbers are the owner's, and for anyone else this part is not drawn and not explained.
 */
export default function GoalTab({ org, chart, unit }: TabProps) {
  const api = useApi()
  const { t } = useI18n()
  const changes = useTargetChanges({ org, chart, unit })
  const [sheet, setSheet] = useState<SheetMode>()
  const unitLabel = chart.units.find((one) => one.id === unit)?.label
  // Stryker disable next-line ConditionalExpression: a sheet is opened only for a unit the chart lists, which has its label
  const openSheet = sheet === undefined || unitLabel === undefined ? undefined : { mode: sheet, unitLabel }
  const editOf = (goal: Goal): CardEdit | undefined => {
    const own = goal.own
    if (!changes.isOffered || own === undefined) return undefined
    const isHeld = changes.held.some((one) => one.kpi === goal.kpi.id)
    return { isDisabled: isHeld, describedBy: isHeld ? heldLineId(goal.kpi.id) : undefined, onEdit: () => setSheet({ kpi: goal.kpi, own }) }
  }
  const read = useRead(outcomesQuery(api, org, DAYS))
  const goals = goalsOf(chart, unit)
  const numbers = numbersOf(read)
  return (
    <section className="unit-goal">
      <div className="unit-goal-head">
        <h3>{t.unitGoal.title}</h3>
        {changes.choices.length === 0 ? null : <button type="button" className="btn" onClick={() => setSheet({ choices: changes.choices })}>{t.unitTargetEditor.setTarget}</button>}
      </div>
      <p className="muted unit-goal-scope">{t.unitGoal.scope}</p>
      <TargetNotices held={changes.held} chart={chart} unit={unit} findKpi={changes.findKpi} />
      {goals.length === 0 ? (
        <div className="unit-goal-empty">
          <h4>{t.unitGoal.empty.title}</h4>
          <p className="muted">{t.unitGoal.empty.text}</p>
        </div>
      ) : (
        <>
          {numbers.state === 'failed' ? <p className="muted" role="status">{t.unitGoal.numbersUnread}</p> : null}
          {numbers.state === 'ready' ? <p className="muted unit-goal-scope">{t.unitResults.scope}</p> : null}
          <div className="unit-goal-list">{goals.map((goal) => <GoalCard key={goal.kpi.id} org={org} goal={goal} numbers={numbers} edit={editOf(goal)} />)}</div>
          {goals.some((goal) => goal.above !== undefined) ? <p className="muted unit-goal-scope">{t.unitGoal.aboutAbove}</p> : null}
        </>
      )}
      {openSheet === undefined ? null : (
        <Suspense fallback={<Loading><Skeleton kind="short" /></Loading>}>
          <TargetSheet org={org} unit={unit} unitLabel={openSheet.unitLabel} mode={openSheet.mode} onClose={() => setSheet(undefined)} onComplete={(answer, request) => { changes.completed(answer, request); setSheet(undefined) }} />
        </Suspense>
      )}
    </section>
  )
}
