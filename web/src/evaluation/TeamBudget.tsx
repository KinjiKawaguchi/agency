import { useApi } from '../api/context'
import { ApiError } from '../api/client'
import { failureText } from '../api/failure'
import { aboutQuery } from '../api/queries'
import { budgetQuery } from '../api/lazyQueries/evaluation'
import { useI18n } from '../i18n'
import { completeOf, errorOf } from '../reading/reading'
import { useRead } from '../reading/useRead'
import { Loading, Skeleton } from '../shared/Skeleton'
import { BudgetMeter } from './BudgetMeter'
import '../i18n/areas/evaluation'

/**
 * A team's weekly budget. A node that lists the `budget` capability says it: the meter shows that answer. A node that does not is not asked,
 * and the page says what the plan states (the weekly budget) and that the node does not report the week's spend; it computes nothing itself.
 */
export function TeamBudget({ org, team, planned }: { org: string; team: string; planned: number | undefined }) {
  const { t, fmt } = useI18n()
  const text = t.evaluation.effort.budget
  const api = useApi()
  const about = useRead(aboutQuery(api))
  const hasBudget = completeOf(about)?.capabilities.includes('budget') === true
  const budget = useRead({ ...budgetQuery(api, org, team), enabled: hasBudget })
  const plain = planned === undefined ? null : <p className="muted ev-plan-note">{text.plain(fmt.money(planned))}</p>
  if (about.status === 'unreadable') return <p className="empty" role="alert">{failureText(t, errorOf(about.failures))}</p>
  if (about.status !== 'complete') return <Loading quiet><Skeleton kind="short" /></Loading>
  if (!hasBudget) return plain
  if (budget.status === 'complete') return <BudgetMeter status={budget.value} />
  if (budget.status !== 'unreadable') return <Loading quiet><Skeleton kind="short" /></Loading>
  const failure = errorOf(budget.failures)
  if (failure instanceof ApiError && failure.status === 404) return plain
  return <p className="empty" role="alert">{failureText(t, failure)}</p>
}
