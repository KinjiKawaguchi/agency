import type { Kpi } from '../../../../../../../bindings/Kpi'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { Button } from '@/shared/ui/button'
import { formatGoalValue } from './format'
import type { Numbers } from './GoalCard'
import type { NumberGroup } from './numberGroups'
import { Spark } from './Spark'
import { useNumberGroups } from './useNumberGroups'
import '@/i18n/areas/durationUnits'
import '@/i18n/areas/outcomes'
import '@/i18n/areas/unitGoal'
import '@/i18n/areas/unitGoalAdd'

interface Props {
  org: string
  kpis: readonly Kpi[]
  numbers: Numbers
  onPick: (kpi: Kpi) => void
}

/** The first step of a new target: the numbers it can be set for, each a card with where the number stands and how it has moved. */
export function NumberPick({ org, kpis, numbers, onPick }: Props) {
  const { t } = useI18n()
  const { status, groups, nameOf } = useNumberGroups(org, kpis)
  const titleOf = (from: NonNullable<NumberGroup['from']>): string => (from === 'hand' ? t.unitGoalAdd.byHand : nameOf(from.plugin))
  return (
    <div className="goal-pick">
      <h3>{t.unitGoalAdd.pick}</h3>
      {numbers.state === 'failed' ? <p className="muted" role="status">{t.unitGoal.numbersUnread}</p> : null}
      {status === 'failed' ? <p className="muted" role="status">{t.unitGoalAdd.sourcesUnread}</p> : null}
      {status === 'loading' ? <Loading><Skeleton /></Loading> : null}
      {groups.map(({ key, from, kpis: some }) => (
        <section key={key}>
          {from === undefined ? null : <h4><Icon name={from === 'hand' ? 'edit' : 'plug'} />{titleOf(from)}</h4>}
          <ul className="goal-numbers">
            {some.map((kpi) => <li key={kpi.id}><NumberCard kpi={kpi} numbers={numbers} onPick={onPick} /></li>)}
          </ul>
        </section>
      ))}
    </div>
  )
}

function NumberCard({ kpi, numbers, onPick }: { kpi: Kpi; numbers: Numbers; onPick: (kpi: Kpi) => void }) {
  const { t, locale } = useI18n()
  const points = numbers.state === 'ready' ? numbers.outcomes.series.find((one) => one.kpi.id === kpi.id)?.points : undefined
  const last = points?.at(-1)
  return (
    <Button variant="outline" className="goal-number" onClick={() => onPick(kpi)}>
      <span>{kpi.label}</span>
      {numbers.state === 'loading' ? <Loading quiet><Skeleton kind="short" /></Loading> : null}
      {numbers.state !== 'ready' ? null : last === undefined ? <span className="muted">{t.outcomes.chartNoData}</span> : <b>{formatGoalValue(last.value, kpi, locale, t.durationUnits)}</b>}
      {points === undefined ? null : <Spark values={points.map((point) => point.value)} />}
    </Button>
  )
}
