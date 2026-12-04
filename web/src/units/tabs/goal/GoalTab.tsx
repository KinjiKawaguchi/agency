// reading-exception(2027-01-31, #1733): read with the query's own result, not yet through the reading type
import { useQuery } from '@tanstack/react-query'
import type { TabProps } from '..'
import { useApi } from '../../../api/context'
import { outcomesQuery } from '../../../api/queries'
import { useI18n } from '../../../i18n'
import { isNotTheOwner } from '../../../outcomes/useOutcomesAccess'
import { goalsOf } from './goalModel'
import { GoalCard, type Numbers } from './GoalCard'
import '../../../i18n/areas/unitGoal'
import '../../../i18n/areas/unitResults'
import '../../../theme/flat.css'
import './goal.css'
import './kpiNumbers.css'

/** How many days of a KPI's numbers the course draws: the Results tab's. */
const DAYS = 90

/**
 * The targets of a unit, and for the owner the course of each KPI's numbers beside them. The targets are in the signed definition, so every reader sees them;
 * the numbers are the owner's, and for anyone else this part is not drawn and not explained.
 */
export default function GoalTab({ org, chart, unit }: TabProps) {
  const api = useApi()
  const { t } = useI18n()
  const read = useQuery(outcomesQuery(api, org, DAYS))
  const goals = goalsOf(chart, unit)
  const numbers: Numbers = read.data !== undefined ? { state: 'ready', outcomes: read.data } : read.isPending ? { state: 'loading' } : isNotTheOwner(read.error) ? { state: 'none' } : { state: 'failed' }
  return (
    <section className="unit-goal">
      <h3>{t.unitGoal.title}</h3>
      <p className="muted unit-goal-scope">{t.unitGoal.scope}</p>
      {goals.length === 0 ? (
        <div className="unit-goal-empty">
          <h4>{t.unitGoal.empty.title}</h4>
          <p className="muted">{t.unitGoal.empty.text}</p>
        </div>
      ) : (
        <>
          {numbers.state === 'failed' ? <p className="muted" role="status">{t.unitGoal.numbersUnread}</p> : null}
          {numbers.state === 'ready' ? <p className="muted unit-goal-scope">{t.unitResults.scope}</p> : null}
          <div className="unit-goal-list">{goals.map((goal) => <GoalCard key={goal.kpi.id} org={org} goal={goal} numbers={numbers} />)}</div>
          {goals.some((goal) => goal.above !== undefined) ? <p className="muted unit-goal-scope">{t.unitGoal.aboutAbove}</p> : null}
        </>
      )}
    </section>
  )
}
