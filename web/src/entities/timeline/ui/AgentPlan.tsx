// One team's account of an agent: what runs in the background on no step, and the plan.
import type { AgentTimeline } from '@/api/calls/timelines'
import { useI18n } from '@/i18n'
import '@/i18n/areas/timeline'
import { shownPlan } from '../model/shownPlan'
import { PlanRows, RunLine, type PlanTeam } from './PlanRows'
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
  return (
    <div className="tl">
      {agent.isUnreadable ? (
        <p className="tl-failed">
          <WarningMark />
          <span>{text.unreadable}</span>
        </p>
      ) : (
        <>
          {plan.runs.map((run) => (
            <p key={run.id} className="tl-loose">
              <RunLine run={run} />
            </p>
          ))}
          {plan.rows.length === 0 ? <p className="tl-empty">{text.noPlan}</p> : <PlanRows rows={plan.rows} team={team} />}
        </>
      )}
    </div>
  )
}
