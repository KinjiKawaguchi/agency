import type { KpiInfo, Reading, Readings } from '@/api/outcomesApi'
import { useI18n } from '@/i18n'
import { Part } from '@/shared/Part'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { formatGoalChange, formatGoalValue, isWrittenAsZero } from './format'
import { KeptNote } from './KeptNote'
import { movementOf } from './movement'
import { refusalOf } from './refusal'
import '@/i18n/areas/outcomes'
import '@/i18n/areas/durationUnits'

/** A change over its baseline as a percent with its sign; a ratio that is written as 0% has none. */
function signedRatio(ratio: number, percent: (value: number) => string): string {
  const shown = percent(Math.abs(ratio) * 100)
  // Stryker disable next-line EqualityOperator: a ratio of 0 is written as 0% and takes the first branch, so > and >= draw the same
  return `${shown === percent(0) ? '' : ratio > 0 ? '+' : '−'}${shown}`
}

interface RowProps {
  reading: Reading
  kpi: KpiInfo | undefined
  /** The titles of the epics that overlap, when the answer has them; the reference otherwise. */
  titleOf: (epic: string) => string
}

/** One aim of a team's plan: why it can or cannot be read, and, when it can, the two numbers and how they moved. Never "because". */
function ReadingRow({ reading, kpi, titleOf }: RowProps) {
  const { t, fmt, locale } = useI18n()
  const text = t.outcomes.readings
  const show = (value: number): string => (kpi === undefined ? String(value) : formatGoalValue(value, kpi, locale, t.durationUnits))
  const { before, after, change } = reading
  const refusal = refusalOf(reading, text.states, fmt.shortDate)
  return (
    <li className="unit-goal-reading">
      <h5>{reading.epicTitle ?? reading.epic}</h5>
      <p className="muted">
        {text.aimedAt(kpi?.label ?? reading.kpi)}
        {reading.shippedOn === undefined ? '' : ` · ${text.shipped(fmt.shortDate(reading.shippedOn))}`}
      </p>
      {refusal === undefined ? null : <p className="unit-goal-refusal">{refusal}</p>}
      {reading.state !== 'ready' || before === undefined || after === undefined ? null : (
        <>
          <p>{text.ready(show(before.value), fmt.shortDate(before.date), show(after.value), fmt.shortDate(after.date))}</p>
          {change === undefined || kpi === undefined ? null : <Move before={before.value} after={after.value} change={change} changeRatio={reading.changeRatio} kpi={kpi} />}
          <p className="muted">{text.correlation}</p>
          {reading.overlapping.length === 0 ? null : <p className="unit-goal-overlap">{text.overlap(reading.overlapping.map(titleOf).join(', '))}</p>}
        </>
      )}
    </li>
  )
}

interface MoveProps {
  before: number
  after: number
  change: number
  changeRatio: number | undefined
  kpi: KpiInfo
}

/** How the measure moved from before the work shipped to after it: which way, by how much, and better or worse where the KPI says which way is better. */
function Move({ before, after, change, changeRatio, kpi }: MoveProps) {
  const { t, fmt, locale } = useI18n()
  const words = t.outcomes.movement
  const movement = movementOf(before, after, kpi.goodWhen, isWrittenAsZero(after - before, kpi, locale, t.durationUnits))
  return (
    <p className={`unit-goal-move${movement.quality === undefined ? '' : ` is-${movement.quality}`}`}>
      {`${words.lead(words[movement.direction])} `}
      {formatGoalChange(change, kpi, locale, t.durationUnits)}
      {changeRatio === undefined ? '' : ` (${signedRatio(changeRatio, fmt.percent)})`}
      {movement.quality === undefined ? null : <b className="unit-goal-quality">{words[movement.quality]}</b>}
    </p>
  )
}

interface SectionProps {
  /** Nothing while the node has not answered: the heading and the lead are drawn, and a bar stands where the teams' rows go. */
  readings: Readings | undefined
  kpis: readonly KpiInfo[]
  teamLabels: ReadonlyMap<string, string>
  /** What is said when none of the teams shown has an aim: of the org, or of a unit. */
  none: string
  /** The work that is said elsewhere on the screen: it has no row here, and the rows that overlap it still name it. */
  isTold?: ((reading: Reading) => boolean) | undefined
  /** When the readings were read, where they could not be read since. */
  keptFrom?: number | undefined
}

/** The readings of the teams given, by team, in the order of the plan. With no aims, `none` is said. */
export function ReadingsSection({ readings, kpis, teamLabels, none, isTold, keptFrom }: SectionProps) {
  const { t } = useI18n()
  const text = t.outcomes.readings
  return (
    <Part className="unit-goal-readings" title={text.title} icon="check" about={text.lead}>
      <KeptNote from={keptFrom} />
      {readings === undefined ? (
        <Loading quiet>
          <Skeleton kind="box" />
        </Loading>
      ) : (
        <Teams readings={readings} kpis={kpis} teamLabels={teamLabels} none={none} isTold={isTold} />
      )}
    </Part>
  )
}

/** The teams of an answer, each with its readings; drawn once the node has answered. */
function Teams({ readings, kpis, teamLabels, none, isTold }: SectionProps & { readings: Readings }) {
  const { t } = useI18n()
  const text = t.outcomes.readings
  const titles = new Map(readings.readings.map((one) => [one.epic, one.epicTitle ?? one.epic]))
  const rows = isTold === undefined ? readings.readings : readings.readings.filter((one) => !isTold(one))
  const teams = [...new Set(rows.map((one) => one.team))]
  if (teams.length === 0) return <p className="muted">{none}</p>
  return teams.map((team) => (
    <section key={team} className="unit-goal-team">
      <h4>{text.team(teamLabels.get(team) ?? team)}</h4>
      <ul className="unit-goal-reading-list">
        {rows
          .filter((one) => one.team === team)
          .map((one) => (
            <ReadingRow key={`${one.epic}/${one.kpi}`} reading={one} kpi={kpis.find((kpi) => kpi.id === one.kpi)} titleOf={(epic) => titles.get(epic) ?? epic} />
          ))}
      </ul>
    </section>
  ))
}
