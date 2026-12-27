import { useId } from 'react'
import type { Objective } from '@/api/metricsApi'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Badge } from '@/shared/ui/badge'
import { Info } from '@/shared/ui/info'
import { groupName } from '../model/groupName'
import { useTimes } from './useTimes'
import '@/i18n/areas/latency'
import '@/i18n/areas/metrics'

/** The times the operator set, and what the node says of each: it is the node that compares, so this only says it. */
export function Goals({ goals }: { goals: readonly Objective[] }) {
  const { t } = useI18n()
  const text = t.latency
  const { ms } = useTimes()
  const id = useId()
  if (goals.length === 0) return null
  return (
    <section className="latency-kind" aria-labelledby={id}>
      <header>
        <div>
          <h2 id={id}>
            <Icon name="check" />
            {text.goals}
          </h2>
          <Info label={text.aboutKind(text.goals)}>{text.aboutGoals}</Info>
        </div>
      </header>
      <ul>
        {goals.map((goal) => (
          <li key={goal.group} className="latency-goal">
            <b>{groupName(t.metrics.groups.names, goal.group)}</b>{' '}
            <span>
              {text.goal(ms(goal.p95Ms))} {goal.measuredP95Ms === undefined ? null : <small>{text.measured(ms(goal.measuredP95Ms))}</small>}
            </span>{' '}
            <Badge variant={goal.state === 'notMet' ? 'destructive' : goal.state === 'met' ? 'good' : 'secondary'}>{text.goalStates[goal.state]}</Badge>
          </li>
        ))}
      </ul>
    </section>
  )
}
