import { lazy, Suspense, useMemo } from 'react'
import { useI18n } from '../../../i18n'
import { useActivityStream } from '../../../activity/useActivityStream'
import { useTeamStates } from '../../../teams/useTeams'
import { teamsUnder } from '../../subtree'
import { treeOf } from '../../unitModel'
import type { TabProps } from '..'
import { BlockedWork } from './BlockedWork'
import { FlowFeed } from './FlowFeed'
import { OrgProgress } from './progress/OrgProgress'
import { ParticipantLanes } from './ParticipantLanes'
import { participantsOf } from './participants'
import { TeamNotices } from './TeamNotices'
import { TalkCustodyActions } from './talk/TalkCustodyActions'
import './state.css'
import '../../../i18n/areas/unitParticipants'
import '../../../i18n/areas/unitState'

// The plugins' panels are the owner's and are fetched with the tab only when they are drawn, so that the tab's own weight is the weight it had.
const PluginPanels = lazy(() => import('../../plugins/PluginPanels').then((module) => ({ default: module.PluginPanels })))

/**
 * The 状態 tab: what is happening in the unit's teams now. The people and agents of those teams by state, what each team says of itself and its blocked work (from the
 * team views), and the stream of what happened, read as the live page reads it (from the teams of the unit and of the units under it).
 */
export default function StateTab(props: TabProps) {
  const { chart, unit } = props
  const { t } = useI18n()
  const teams = useMemo(() => teamsUnder(chart, unit), [chart, unit])
  const stream = useActivityStream(teams)
  const { orgs } = useTeamStates()
  const participants = participantsOf(teams, orgs)
  const teamLabels = useMemo(() => new Map(teams.map((team) => [`${team.org}/${team.team}`, team.label])), [teams])
  const labelOf = (key: string): string => teamLabels.get(key) ?? key
  const unread = [...new Set([...stream.failing, ...stream.unreported, ...stream.neverRead])].map(labelOf)
  const isReading = stream.pending.length > 0
  // The org's progress is the org's, so it is told where the org has one top unit: with several, no unit is the org.
  const roots = treeOf(chart).roots
  const isTop = roots.length === 1 && roots[0] === unit
  return (
    <section className="us" aria-label={t.unitState.title}>
      <Suspense fallback={null}>
        <PluginPanels org={chart.org} unit={unit} units={chart.units} />
      </Suspense>
      {isTop ? <OrgProgress org={chart.org} chart={chart} unit={unit} /> : null}
      <div className="us-head">
        <h3>{t.unitState.title}</h3>
        <span className="us-live">
          <i aria-hidden="true" />
          {t.unitState.live}
        </span>
      </div>
      <div className="us-grid">
        <div className="us-col">
          <div className="us-h">{t.unitParticipants.title}</div>
          <TeamNotices lines={participants.teams} />
          <ParticipantLanes participants={participants} isTeamShown={participants.teams.length > 1} />
          <BlockedWork rows={participants.blocked} />
          <TalkCustodyActions {...props} />
        </div>
        <FlowFeed events={stream.events} teamLabels={teamLabels} isReading={isReading} unread={unread} />
      </div>
    </section>
  )
}
