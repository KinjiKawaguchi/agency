import { Link } from '@tanstack/react-router'
import type { Kpi } from '../../../../../../../bindings/Kpi'
import type { Target } from '../../../../../../../bindings/Target'
import type { OrgChart } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Part } from '@/shared/Part'
import { Skeleton } from '@/shared/Skeleton'
import { countsOf, type Counts } from './figureModel'
import { formatGoalDeadline } from './format'
import { FigureValues, Way } from './figureParts'
import { targetsBelow } from './goalModel'
import { KeptNote } from './KeptNote'
import { useShownTarget } from './shownTarget'
import type { UnitStanding } from './useUnitFigures'
import '@/i18n/areas/unitFigures'
import '@/i18n/areas/unitGoal'

interface Props {
  org: string
  chart: OrgChart
  unit: string
  /** Where the units stand by their own numbers, for the owner; `none` for anyone else. */
  standing: UnitStanding
  /** The day of the node's numbers, once they have answered. */
  today: string | undefined
  /** When the numbers were read, where they could not be read since and nothing above says so. */
  keptFrom: number | undefined
}

/**
 * The targets of the units under one, a card for each unit, whose name opens it. They are in the chart, as the unit's own are, so every reader sees them; where each
 * unit stands is said only to the owner, by the unit's own numbers.
 */
export function TargetsBelow({ org, chart, unit, standing, today, keptFrom }: Props) {
  const { t } = useI18n()
  const below = targetsBelow(chart, unit)
  if (below.length === 0) return null
  const counts = standing.state === 'ready' && today !== undefined ? countsOf(below, standing.of, today) : undefined
  return (
    <Part title={t.unitGoal.below} icon="org" end={counts === undefined ? null : <StandCounts {...counts} />}>
      {counts === undefined ? null : <KeptNote from={keptFrom} />}
      <ul className="unit-goal-below">
        {below.map((one) => (
          <li key={one.unit.id}>
            <Link to="/org/{-$org}/{-$unit}" params={{ org, unit: one.unit.id }} search={{ tab: 'goal' }}>
              <Icon name="org" />
              <strong>{one.unit.label}</strong>
              {one.unit.parent === unit || one.above === undefined ? null : <span className="muted">{one.above.label}</span>}
            </Link>
            <ul>{one.targets.map(({ kpi, target }) => <TargetRow key={kpi.id} kpi={kpi} target={target} unit={one.unit.id} standing={standing} today={today} />)}</ul>
          </li>
        ))}
      </ul>
    </Part>
  )
}

/** The counts beside the part's title; one that is none is not said. */
function StandCounts({ met, late, unknown }: Counts) {
  const { t, fmt } = useI18n()
  if (met === 0 && late === 0 && unknown === 0) return null
  return (
    <p className="unit-goal-counts">
      {late === 0 ? null : <span className="is-late"><Icon name="clock" />{t.unitFigures.lateCount(fmt.integer(late))}</span>}
      {met === 0 ? null : <span className="is-met"><Icon name="check" />{t.unitFigures.metCount(fmt.integer(met))}</span>}
      {unknown === 0 ? null : <span className="muted">{t.unitFigures.unknownCount(fmt.integer(unknown))}</span>}
    </p>
  )
}

/** One target of a unit: where the unit stands by its own numbers, and without them the target and its date alone. */
function TargetRow({ kpi, target, unit, standing, today }: { kpi: Kpi; target: Target; unit: string; standing: UnitStanding; today: string | undefined }) {
  const { t, fmt } = useI18n()
  const show = useShownTarget(kpi)
  const figure = standing.state === 'ready' ? standing.of(unit, kpi.id) : undefined
  if (figure === undefined || today === undefined) {
    return (
      <li>
        <span>{kpi.label}</span> <span className="muted">{t.unitGoal.target(show(target.value), formatGoalDeadline(target.by, fmt))}</span>
        {standing.state === 'loading' ? <Skeleton /> : null}
      </li>
    )
  }
  return (
    <li className="unit-goal-standing">
      <span>{kpi.label}</span>
      <FigureValues kpi={kpi} target={target} figure={figure} />
      <Way kpi={kpi} target={target} figure={figure} today={today} />
    </li>
  )
}
