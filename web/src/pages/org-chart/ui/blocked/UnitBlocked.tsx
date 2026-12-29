import { useMemo } from 'react'
import type { OrgChart } from '@/api/clientApi'
import { teamsUnder } from '../../model/subtree'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { hasReplicaNotice } from '@/shared/replicaNotice'
import { Part } from '@/shared/Part'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { useTeamStates } from '@/teams/useTeams'
import { blockedOf } from './blockedOf'
import { BlockedWork } from './BlockedWork'
import { TeamNotices } from './TeamNotices'
import './blocked.css'
import '@/i18n/areas/unitParticipants'

function useBlocked(chart: OrgChart, unit: string) {
  const teams = useMemo(() => teamsUnder(chart, unit), [chart, unit])
  const { orgs } = useTeamStates()
  return blockedOf(teams, orgs)
}

/** What stands in the unit's name line while a team of the unit has not answered: until it has, that nothing there is blocked is not known. It adds no line. */
export function BlockedReading({ chart, unit }: { chart: OrgChart; unit: string }) {
  const { t } = useI18n()
  const { teams } = useBlocked(chart, unit)
  if (!teams.some((line) => line.status === 'loading')) return null
  return (
    <span className="unit-blocked-reading" title={t.unitParticipants.blocked.title}>
      <Loading>
        <span className="sr-only">{t.unitParticipants.blocked.title}</span>
        <Icon name="clock" />
        <Skeleton kind="short" />
      </Loading>
    </span>
  )
}

/** The work of the unit's teams that cannot move, and the teams it could not be read from. With neither, nothing is drawn. */
export default function UnitBlocked({ chart, unit }: { chart: OrgChart; unit: string }) {
  const { t } = useI18n()
  const blocked = useBlocked(chart, unit)
  const isAllRead = blocked.teams.every((line) => line.status === 'loading' || (line.status === 'ready' && !hasReplicaNotice(line.source)))
  if (blocked.rows.length === 0 && isAllRead) return null
  return (
    <Part title={t.unitParticipants.blocked.title} icon="clock" className="unit-blocked">
      <TeamNotices lines={blocked.teams} />
      <BlockedWork rows={blocked.rows} />
    </Part>
  )
}
