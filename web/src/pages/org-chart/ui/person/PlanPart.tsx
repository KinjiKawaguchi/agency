// The timeline of an agent's page. The teams name the agent, so it waits for them to answer; an agent no team names has no record to ask for, and the part is
// not there, which the other parts of the page already say.
import type { AgentNames } from '@/entities/presence'
import { PlanBody, PlanProgress, useAgentPlan, type AgentPlace } from '@/entities/timeline'
import { useI18n } from '@/i18n'
import '@/i18n/areas/timeline'
import { Part } from '@/shared/Part'

const placesOf = (names: ReadonlyMap<string, string>): readonly AgentPlace[] =>
  [...names].map(([key, name]) => {
    const [org = '', team = ''] = key.split('/') // stand-in-ok(index): a team's key is `org/team`, which has both
    return { org, team, name }
  })

export function PlanPart({ identity }: { identity: AgentNames }) {
  const { t } = useI18n()
  const reading = useAgentPlan(identity.status === 'loading' ? undefined : placesOf(identity.names))
  if (reading.status === 'hidden') return null
  if (identity.status === 'known' && identity.names.size === 0) return null
  // With no plan in the teams that were read, a team that was not read may hold one: the record is not known, and is not said to be empty.
  const isNameUnread = identity.status === 'known' && identity.unread.length > 0
  const isUnknown = isNameUnread && reading.status === 'ready' && reading.plans.length === 0 && reading.failed === undefined
  const shown = isNameUnread && reading.status === 'ready' ? { ...reading, isWhole: false } : reading
  return (
    <Part title={t.timeline.title} icon="timeline" end={reading.status === 'ready' ? <PlanProgress progress={reading.progress} /> : undefined}>
      {isUnknown ? <p className="muted">{t.timeline.unreadable}</p> : <PlanBody reading={shown} />}
    </Part>
  )
}
