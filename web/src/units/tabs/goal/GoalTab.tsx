import type { TabProps } from '..'
import { useApi } from '../../../api/context'
import type { Outcomes } from '../../../api/outcomesApi'
import { outcomesQuery, readingsQuery } from '../../../api/queries'
import { useI18n } from '../../../i18n'
import { isNotTheOwner } from '../../../outcomes/useOutcomesAccess'
import { errorOf, type Reading } from '../../../reading/reading'
import { useRead } from '../../../reading/useRead'
import { teamsOfUnit, treeOf } from '../../unitModel'
import { goalsOf } from './goalModel'
import { GoalCard, type Numbers } from './GoalCard'
import { ReadingsSection } from './ReadingsSection'
import '../../../i18n/areas/unitGoal'
import '../../../i18n/areas/unitResults'
import '../../../theme/flat.css'
import './goal.css'
import './kpiNumbers.css'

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
  const read = useRead(outcomesQuery(api, org, DAYS))
  const goals = goalsOf(chart, unit)
  const numbers = numbersOf(read)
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
      <UnitReadings org={org} chart={chart} unit={unit} numbers={numbers} />
    </section>
  )
}

/**
 * The readings of the aims of the unit's teams (its own and those of the units under it), for the owner: how each KPI stood before and after the work
 * shipped. Like the numbers, they are the owner's: for anyone else nothing is drawn and nothing is said.
 */
function UnitReadings({ org, chart, unit, numbers }: Pick<TabProps, 'org' | 'chart' | 'unit'> & { numbers: Numbers }) {
  const api = useApi()
  const { t } = useI18n()
  const read = useRead(readingsQuery(api, org))
  // A viewer the node refuses the owner's numbers or readings to (403, 404) has no section at all: no heading, no bar, no sentence.
  if (numbers.state === 'none') return null
  if (read.status === 'unreadable') return isNotTheOwner(errorOf(read.failures)) ? null : <p className="muted" role="status">{t.unitGoal.readingsUnread}</p>
  const teams = new Set(teamsOfUnit(treeOf(chart), unit))
  const labels = new Map(chart.units.map((one) => [one.id, one.label]))
  const readings = read.status === 'complete' ? { ...read.value, readings: read.value.readings.filter((one) => teams.has(one.team)) } : undefined
  // Stryker disable next-line ArrayDeclaration: without the numbers no aim has a KPI to find, and a list holding no KPI finds none, as the empty one does
  const kpis = numbers.state === 'ready' ? numbers.outcomes.series.map((one) => one.kpi) : []
  return <ReadingsSection readings={readings} kpis={kpis} teamLabels={labels} none={t.unitGoal.readingsNone} />
}
