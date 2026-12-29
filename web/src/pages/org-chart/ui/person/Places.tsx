import type { OrgChart } from '@/api/clientApi'
import { Place } from '@/entities/participant'
import { useI18n } from '@/i18n'
import { Part } from '@/shared/Part'
import '@/i18n/areas/unitPerson'

/** Where a member stands in the org: the levels as they are there, with who else is in the same unit, and a branch for each unit they head besides. */
export function Places({ org, chart, member }: { org: string; chart: OrgChart; member: OrgChart['members'][number] }) {
  const { t } = useI18n()
  const isPlaced = chart.units.some((one) => one.id === member.unit || member.heads.includes(one.id))
  if (!isPlaced) return null
  return (
    <Part title={t.unitPerson.where.title} icon="org">
      <Place chart={chart} member={member} linkOrg={org} />
    </Part>
  )
}
