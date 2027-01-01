import { lazy, Suspense, useState } from 'react'
import type { TabProps } from '..'
import { useApi } from '@/api/context'
import type { Outcomes } from '@/api/outcomesApi'
import { outcomesQuery, readingsQuery } from '@/api/lazyQueries/outcomes'
import { useI18n } from '@/i18n'
import { KeptNote } from './KeptNote'
import { useOwnersRead, type OwnersRead } from './useOwnersRead'
import { useResultsAccess } from './useResultsAccess'
import { Icon } from '@/icons/Icon'
import { Part } from '@/shared/Part'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { teamsOfUnit, treeOf } from '../../../model/unitModel'
import { goalsOf } from './goalModel'
import { GoalCard, type CardEdit, type CardUnit, type Numbers } from './GoalCard'
import type { Goal } from './goalModel'
import type { SheetMode } from './TargetSheet'
import { heldBy, TargetNotices } from './TargetNotices'
import { useTargetChanges } from './useTargetChanges'
import { ReadingsSection } from './ReadingsSection'
import { OrgNumbers } from './OrgNumbers'
import { AddGoal } from './AddGoal'
import { useIsRuleless } from './useIsRuleless'
import { TargetsBelow } from './TargetsBelow'
import { orgProgress } from './parts'
import { ProgressPart, ProgressWaits } from './progress/ProgressWaits'
import { OnDemandPart } from '@/shared/lib/loading'
import { useUnitFigures, type UnitStanding } from './useUnitFigures'
import { toldBy } from './figureModel'
import { rulesToKeep } from '../../plugins/panelRules'
import { PluginsPart } from '../../plugins/PluginsPart'
import { attachableSpecs, isAttachedTo } from '../../plugins/attachable'
import { usePluginSpecs, useUnitPlugins } from '../../plugins/useUnitPlugins'
import '@/i18n/areas/unitGoal'
import '@/i18n/areas/unitResults'
import '@/i18n/areas/unitTargetEditor'
import './goal.css'
import './kpiNumbers.css'

// The forms of a target are fetched when one is drawn.
const TargetSheet = lazy(() => import('./GoalForms').then((module) => ({ default: module.TargetSheet })))
const GoalStart = lazy(() => import('./GoalForms').then((module) => ({ default: module.GoalStart })))

/** How many days of a KPI's numbers the course draws: the org's other KPIs' too, so one read serves both. */
const DAYS = 90

// Stryker disable next-line ObjectLiteral,StringLiteral: the card draws nothing for `none`, as for any state it does not know, so only the name tells it from a made-up one
const NONE: Numbers = { state: 'none' }

/** What the card draws of the numbers: the answer, a bar while it is read, nothing for a viewer the node refuses them to, and that they could not be read. */
function numbersOf({ reading, isRefused, keptFrom }: OwnersRead<Outcomes>): Numbers {
  if (isRefused) return NONE
  if (reading.status === 'complete') return { state: 'ready', outcomes: reading.value, keptFrom }
  return { state: reading.status === 'unreadable' ? 'failed' : 'loading' }
}

/** When the older of the numbers a card shows was read, where one of them could not be read since. */
function keptSince(numbers: Numbers, standing: UnitStanding): number | undefined {
  const times = [numbers, standing].flatMap((one) => (one.state === 'ready' && one.keptFrom !== undefined ? [one.keptFrom] : []))
  return times.length === 0 ? undefined : Math.min(...times)
}

/**
 * The targets of a unit and of the units under it, and for the owner the course of each KPI's numbers beside them, the org's other KPIs and the readings. The targets are in the
 * signed definition, so every reader sees them; the numbers are the owner's, and for anyone else those parts are not drawn and not explained.
 */
export default function GoalTab(props: TabProps) {
  const { org, chart, unit } = props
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
    return { isDisabled: isHeld, describedBy: isHeld ? heldBy(goal.kpi.id) : undefined, onEdit: () => setSheet({ kpi: goal.kpi, own }) }
  }
  const read = useOwnersRead(outcomesQuery(api, org, DAYS))
  // The org's numbers have a check of their own: a viewer the node refuses them to has the targets, and nothing here says there is more.
  const outcomes = useResultsAccess(props)
  const goals = goalsOf(chart, unit)
  const plugins = useUnitPlugins(org, unit)
  const specsRead = usePluginSpecs()
  const specs = specsRead.status === 'available' ? specsRead.value : []
  const attachable = attachableSpecs(specs)
  // The rules of the unit's plugins, as far as the node has said them: a unit whose plugins are not read (not asked, not the owner's, not answered yet) has none to draw.
  const rules = plugins.status === 'available' ? rulesToKeep(plugins.value.panels) : []
  const numbers = numbersOf(read)
  // Where each unit stands by numbers of its own, asked once the node has answered this viewer with the org's numbers.
  const standing = useUnitFigures({ org, unit, version: chart.version }, numbers.state === 'ready')
  const keptFrom = keptSince(numbers, standing)
  const cardUnit: CardUnit = { unit, standing, teamLabels: new Map(chart.units.map((one) => [one.id, one.label])) }
  // How the org is doing is on its top unit: with several top units, none of them is the org.
  const roots = treeOf(chart).roots
  const isTop = roots.length === 1 && roots[0] === unit
  // A unit with no target that has rules keeps to those: the targets' own words wait for a target to be set.
  const isKeptByRules = goals.length === 0 && rules.length > 0
  const catalog = goals.length === 0 && plugins.status === 'available' && plugins.value.panels.length === 0
    ? attachable.filter((plugin) => !isAttachedTo(plugin, org, unit)) : []
  // It has a key, as each of the targets' parts has, so that the plugins keep what is open in them when a rule is broken and they come first.
  // It comes with the tab and not after it: a unit without a target can have nothing else here, and what stands under it would move.
  const plugged = <PluginsPart key="plugins" org={org} unit={unit} chart={chart} read={plugins} specs={specs} specsFailure={specsRead.status === 'unknown' ? specsRead.error : undefined} canAdd={attachable.length > 0} catalog={catalog} hasTargets={goals.length > 0} />
  // The unit whose dialog of a new target is open. While it is, the tab does not turn into the start below, which would take the dialog and what is typed in it away.
  const [addingTo, setAddingTo] = useState<string>()
  // A dialog that has left the screen (another unit is shown, or no number is left to choose) is closed, so that it does not open by itself later.
  if (addingTo !== undefined && (addingTo !== unit || changes.choices.length === 0)) setAddingTo(undefined)
  // A unit with nothing to show of targets, but numbers to set one for, begins with the way to the first one. A unit that keeps to rules has no such start.
  const isRuleless = useIsRuleless(unit, plugins.status, rules.length)
  const isStart = goals.length === 0 && isRuleless && changes.choices.length > 0 && addingTo !== unit
  const targets = [
    isStart ? (
      <Suspense key="targets" fallback={<Loading><Skeleton /></Loading>}>
        <GoalStart key={unit} org={org} unit={unit} kpis={changes.choices} numbers={numbers} onComplete={changes.completed} />
      </Suspense>
    ) : (isKeptByRules || catalog.length > 0) && changes.choices.length === 0 ? null : (
      <Part key="targets" title={t.unitGoal.title} icon="target" about={isKeptByRules ? undefined : <>{t.unitGoal.scope}{goals.some((goal) => goal.above !== undefined) ? <> <span>{t.unitGoal.aboutAbove}</span></> : null}</>} end={changes.choices.length === 0 ? null : <AddGoal key={unit} org={org} unit={unit} kpis={changes.choices} numbers={numbers} onComplete={changes.completed} isOpen={addingTo === unit} onOpen={() => setAddingTo(unit)} onClose={() => setAddingTo(undefined)} />}>
        {goals.length === 0 && rules.length === 0 && plugins.status !== 'loading' ? <NoTargets /> : null}
        {goals.length === 0 ? null : <Goals org={org} goals={goals} numbers={numbers} keptFrom={keptFrom} of={cardUnit} isWholeOrg={isTop} editOf={editOf} />}
      </Part>
    ),
    <TargetsBelow key="below" org={org} chart={chart} unit={unit} standing={standing} today={numbers.state === 'ready' ? numbers.outcomes.until : undefined} keptFrom={goals.length === 0 ? keptFrom : undefined} />,
    outcomes === 'available' ? <OrgNumbers key="numbers" org={org} drawnAbove={new Set(goals.map((goal) => goal.kpi.id))} /> : null,
    isTop ? (
      // Nothing of it is told to a viewer the node refuses the org's numbers to.
      <OnDemandPart key="progress" source={orgProgress} shape={<ProgressWaits />} around={(standing) => (outcomes === 'none' ? null : <ProgressPart>{standing}</ProgressPart>)}>
        {(OrgProgress) => <OrgProgress org={org} chart={chart} unit={unit} />}
      </OnDemandPart>
    ) : null,
    outcomes === 'available' ? <UnitReadings key="readings" org={org} chart={chart} unit={unit} numbers={numbers} goals={goals} standing={standing} /> : null,
  ]
  return (
    <div className="unit-goal">
      <TargetNotices held={changes.held} chart={chart} unit={unit} findKpi={changes.findKpi} />
      {catalog.length > 0 || rules.some((one) => one.standing === 'broken') ? [plugged, ...targets] : [...targets, plugged]}
      {openSheet === undefined ? null : (
        <Suspense fallback={<Loading><Skeleton kind="short" /></Loading>}>
          <TargetSheet org={org} unit={unit} unitLabel={openSheet.unitLabel} mode={openSheet.mode} onClose={() => setSheet(undefined)} onComplete={(answer, request) => { changes.completed(answer, request); setSheet(undefined) }} />
        </Suspense>
      )}
    </div>
  )
}

function NoTargets() {
  const { t } = useI18n()
  return (
    <div className="unit-goal-empty">
      <Icon name="target" />
      <h4>{t.unitGoal.empty.title}</h4>
      <p className="muted">{t.unitGoal.empty.text}</p>
    </div>
  )
}

/** The cards of the unit's KPIs, and what is said once for all of them: whose the numbers are, or that they could not be read. */
function Goals({ org, goals, numbers, keptFrom, of, isWholeOrg, editOf }: { org: string; goals: readonly Goal[]; numbers: Numbers; keptFrom: number | undefined; of: CardUnit; isWholeOrg: boolean; editOf: (goal: Goal) => CardEdit | undefined }) {
  const { t } = useI18n()
  return (
    <>
      {numbers.state === 'failed' || of.standing.state === 'failed' ? <p className="muted" role="status">{t.unitGoal.numbersUnread}</p> : null}
      <KeptNote from={keptFrom} />
      {numbers.state === 'ready' && of.standing.state === 'none' ? <p className="muted unit-goal-scope">{t.unitResults.scope}</p> : null}
      <div className="unit-goal-list">{goals.map((goal) => <GoalCard key={goal.kpi.id} org={org} goal={goal} numbers={numbers} of={of} isWholeOrg={isWholeOrg} edit={editOf(goal)} />)}</div>
    </>
  )
}

/**
 * The org's readings of the unit's teams, less the work its cards already say: its numbers, or the day they will be known. What is left is the work aimed at a KPI the
 * unit has no target for, work not finished, and why a reading cannot be made. Under cards that say all of it, there is no section.
 */
function UnitReadings({ org, chart, unit, numbers, goals, standing }: Pick<TabProps, 'org' | 'chart' | 'unit'> & { numbers: Numbers; goals: readonly Goal[]; standing: UnitStanding }) {
  const api = useApi()
  const { t } = useI18n()
  const { reading: read, isRefused, keptFrom } = useOwnersRead(readingsQuery(api, org))
  // A viewer the node refuses the readings to (403, 404) has no section at all: no heading, no bar, no sentence.
  if (isRefused) return null
  if (read.status === 'unreadable') return <p className="muted" role="status">{t.unitGoal.readingsUnread}</p>
  const teams = new Set(teamsOfUnit(treeOf(chart), unit))
  const labels = new Map(chart.units.map((one) => [one.id, one.label]))
  const hasCards = goals.length > 0
  // Under cards, which rows there are is not known until the unit's own figures have answered.
  const isWaiting = hasCards && (numbers.state === 'loading' || standing.state === 'loading')
  const readings = read.status === 'complete' && !isWaiting ? { ...read.value, readings: read.value.readings.filter((one) => teams.has(one.team)) } : undefined
  const figures = standing.state === 'ready' ? goals.filter((goal) => goal.own !== undefined).map((goal) => standing.of(unit, goal.kpi.id)) : []
  const isTold = toldBy(figures.filter((one) => one !== undefined))
  if (hasCards && standing.state === 'ready' && readings?.readings.every(isTold) === true) return null
  // Stryker disable next-line ArrayDeclaration: without the numbers no aim has a KPI to find, and a list holding no KPI finds none, as the empty one does
  const kpis = numbers.state === 'ready' ? numbers.outcomes.series.map((one) => one.kpi) : []
  return <ReadingsSection readings={readings} kpis={kpis} teamLabels={labels} none={t.unitGoal.readingsNone} isTold={isTold} keptFrom={keptFrom} />
}
