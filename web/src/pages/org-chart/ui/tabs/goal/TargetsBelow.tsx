import { Link } from '@tanstack/react-router'
import type { Kpi } from '../../../../../../../bindings/Kpi'
import type { Target } from '../../../../../../../bindings/Target'
import type { OrgChart } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Part } from '@/shared/Part'
import { targetsBelow } from './goalModel'
import { useShownTarget } from './shownTarget'
import '@/i18n/areas/unitGoal'

/** The targets of the units under one, a card for each unit, whose name opens it. They are in the chart, as the unit's own are, so every reader sees them; where the unit stands is not in it. */
export function TargetsBelow({ org, chart, unit }: { org: string; chart: OrgChart; unit: string }) {
  const { t } = useI18n()
  const below = targetsBelow(chart, unit)
  if (below.length === 0) return null
  return (
    <Part title={t.unitGoal.below} icon="org">
      <ul className="unit-goal-below">
        {below.map((one) => (
          <li key={one.unit.id}>
            <Link to="/org/{-$org}/{-$unit}" params={{ org, unit: one.unit.id }} search={{ tab: 'goal' }}>
              <Icon name="org" />
              <strong>{one.unit.label}</strong>
              {one.unit.parent === unit || one.above === undefined ? null : <span className="muted">{one.above.label}</span>}
            </Link>
            <ul>{one.targets.map(({ kpi, target }) => <TargetRow key={kpi.id} kpi={kpi} target={target} />)}</ul>
          </li>
        ))}
      </ul>
    </Part>
  )
}

function TargetRow({ kpi, target }: { kpi: Kpi; target: Target }) {
  const { t, fmt } = useI18n()
  const show = useShownTarget(kpi)
  return <li><span>{kpi.label}</span> <span className="muted">{t.unitGoal.target(show(target.value), fmt.calendarDate(target.by))}</span></li>
}
