import { useMemo } from 'react'
import type { OrgChart } from '@/api/clientApi'
import { teamsUnder } from '../../model/subtree'
import { useI18n } from '@/i18n'
import { hasReplicaNotice } from '@/shared/ReplicaNotice'
import { Part } from '@/shared/Part'
import { useTeamStates } from '@/teams/useTeams'
import { blockedOf } from './blockedOf'
import { BlockedWork } from './BlockedWork'
import { TeamNotices } from './TeamNotices'
import './blocked.css'
import '@/i18n/areas/unitParticipants'

/** The work of the unit's teams that cannot move, and the teams it could not be read from. With neither, nothing is drawn. */
export default function UnitBlocked({ chart, unit }: { chart: OrgChart; unit: string }) {
  const { t } = useI18n()
  const teams = useMemo(() => teamsUnder(chart, unit), [chart, unit])
  const { orgs } = useTeamStates()
  const blocked = blockedOf(teams, orgs)
  const isAllRead = blocked.teams.every((line) => line.status === 'loading' || (line.status === 'ready' && !hasReplicaNotice(line.source)))
  if (blocked.rows.length === 0 && isAllRead) return null
  return (
    <Part title={t.unitParticipants.blocked.title} icon="clock" className="unit-blocked">
      <TeamNotices lines={blocked.teams} />
      <BlockedWork rows={blocked.rows} />
    </Part>
  )
}
