import { useMemo } from 'react'
import { useI18n } from '../../../i18n'
import { useActivityStream } from '../../../live/useActivityStream'
import { teamsUnder } from '../../subtree'
import { treeOf } from '../../unitModel'
import type { TabProps } from '..'
import { useAgentStates } from '../../useAgentStates'
import { TalkToOrgAgent } from '../../../talk/TalkTo'
import { AgentsList } from './AgentsList'
import { FlowFeed } from './FlowFeed'
import { OrgProgress } from './progress/OrgProgress'
import './state.css'
import '../../../i18n/areas/unitState'

/**
 * The 状態 tab: what is happening in the unit's teams now. The stream of what happened, read as the live page reads it (from the teams of the unit and of the
 * units under it); the state of each agent and the tasks in hand come with their own slices.
 */
export default function StateTab({ org, chart, unit }: TabProps) {
  const { t } = useI18n()
  const teams = useMemo(() => teamsUnder(chart, unit), [chart, unit])
  const stream = useActivityStream(teams)
  const { readings, isLoading } = useAgentStates(org)
  const teamLabels = useMemo(() => new Map(teams.map((team) => [`${team.org}/${team.team}`, team.label])), [teams])
  const labelOf = (key: string): string => teamLabels.get(key) ?? key
  const unread = [...new Set([...stream.failing, ...stream.unreported, ...stream.neverRead])].map(labelOf)
  const isReading = stream.pending.length > 0
  // The org's progress is the org's, so it is told where the org has one top unit: with several, no unit is the org.
  const roots = treeOf(chart).roots
  const isTop = roots.length === 1 && roots[0] === unit
  return (
    <section className="us" aria-label={t.unitState.title}>
      {isTop ? <OrgProgress org={org} chart={chart} unit={unit} /> : null}
      <div className="us-head">
        <h3>{t.unitState.title}</h3>
        <span className="us-live">
          <i aria-hidden="true" />
          {t.unitState.live}
        </span>
      </div>
      <div className="us-grid">
        <AgentsList chart={chart} unit={unit} readings={readings} isReading={isLoading} trailing={(member) => <TalkToOrgAgent org={chart.org} member={member} className="us-talk" isIcon />} />
        <FlowFeed events={stream.events} teamLabels={teamLabels} isReading={isReading} unread={unread} />
      </div>
    </section>
  )
}
