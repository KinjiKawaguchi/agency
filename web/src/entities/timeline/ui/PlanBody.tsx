// What stands under the heading of a timeline, wherever it is: bars until the node has answered, the failure with a way to read again, or the plan.
import { useI18n } from '@/i18n'
import '@/i18n/areas/timeline'
import { Nothing } from '@/shared/Part'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { PlainButton } from '@/shared/ui/plain-button'
import type { AgentPlanReading } from '../model/useAgentPlan'
import type { PlanTeam } from './PlanRows'
import { AgentPlan } from './AgentPlan'
import { WarningMark } from './TimelineIcons'
import './timeline.css'

function PlanFailed({ why, onRetry }: { why: string; onRetry: () => void }) {
  const { t } = useI18n()
  return (
    <div className="tl-failed" role="alert">
      <WarningMark />
      <span>{t.loading.failed(t.timeline.what, why)}</span>
      <PlainButton look="outline" onClick={onRetry}>
        {t.loading.tryAgain}
      </PlainButton>
    </div>
  )
}

export function PlanBody({ reading, requests }: { reading: AgentPlanReading; requests?: PlanTeam['requests'] }) {
  const { t } = useI18n()
  if (reading.status === 'hidden') return null
  if (reading.status === 'loading') {
    return (
      <Loading>
        <div className="tl-loading">
          <Skeleton />
          <Skeleton />
          <Skeleton kind="short" />
        </div>
      </Loading>
    )
  }
  if (reading.status === 'failed') return <PlanFailed why={reading.why} onRetry={reading.retry} />
  return (
    <>
      {reading.failed === undefined ? null : <PlanFailed why={reading.failed.why} onRetry={reading.failed.retry} />}
      {reading.plans.length === 0 && reading.isWhole ? <Nothing icon="timeline">{t.timeline.noPlan}</Nothing> : null}
      {reading.plans.map(({ org, team, agent, generatedAt }) => (
        <AgentPlan key={`${org}/${team}`} agent={agent} generatedAt={generatedAt} team={{ org, team, requests }} />
      ))}
    </>
  )
}
