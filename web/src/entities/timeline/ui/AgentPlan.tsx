// One team's account of an agent: what runs in the background on no step, the plan, and under one row what ran.
import type { AgentTimeline } from '@/api/calls/timelines'
import { useI18n } from '@/i18n'
import '@/i18n/areas/timeline'
import { shownPlan } from '../model/shownPlan'
import { PlanRows, type PlanTeam } from './PlanRows'
import { EndedRuns, RunRows } from './RunRows'
import { WarningMark } from './TimelineIcons'
import './timeline.css'

interface AgentPlanProps {
  agent: AgentTimeline
  /** The time of the answer, against which how long a step has taken is worked out. */
  generatedAt: string
  team: PlanTeam
}

export function AgentPlan({ agent, generatedAt, team }: AgentPlanProps) {
  const { t } = useI18n()
  const text = t.timeline
  const plan = shownPlan(agent, generatedAt)
  const isEmpty = plan.rows.length + plan.underWay.length + plan.ended.length === 0
  return (
    <div className="tl">
      {agent.isUnreadable ? (
        <p className="tl-failed">
          <WarningMark />
          <span>{text.unreadable}</span>
        </p>
      ) : (
        <>
          {plan.underWay.length === 0 ? null : <RunRows rows={plan.underWay} kind="doing" />}
          {plan.rows.length === 0 ? null : <PlanRows rows={plan.rows} team={team} />}
          {plan.ended.length === 0 ? null : <EndedRuns rows={plan.ended} />}
          {isEmpty ? <p className="tl-empty">{text.noPlan}</p> : null}
        </>
      )}
    </div>
  )
}
