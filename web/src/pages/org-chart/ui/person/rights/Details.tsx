import { useId } from 'react'
import { useQueryClient } from '@tanstack/react-query'
import type { ChartMember, OrgChart } from '@/api/clientApi'
import { useApi } from '@/api/context'
import { permissionsQuery } from '@/api/lazyQueries/permissions'
import { useReadDetail } from '@/reading/useRead'
import { useI18n } from '@/i18n'
import { Part } from '@/shared/Part'
import { Skeleton } from '@/shared/Skeleton'
import { Button } from '@/shared/ui/button'
import { Rights } from './Rights'
import { labelsOf } from './labels'
import '@/i18n/areas/orgPermissions'
import '@/i18n/areas/unitPerson'
import './rights.css'

/** A failed refresh clears every line, even when the query still has its previous answer. */
export default function Details({ chart, member }: { chart: OrgChart; member: ChartMember }) {
  const { t, fmt } = useI18n()
  const text = t.orgPermissions
  const client = useQueryClient()
  const { org, version } = chart
  const { id, kind } = member
  const query = permissionsQuery(useApi(), { org, version, id, kind }, useId())
  const { reading, failedAt, readAt } = useReadDetail(query)
  const labels = labelsOf(chart)
  return (
    <Part title={t.unitPerson.permissions.title} icon="shield" about={text.about}>
      {reading.status === 'loading' ? <Skeleton kind="line" /> : reading.status !== 'complete' || reading.refreshFailed !== undefined || (failedAt > 0 && failedAt >= readAt) ? (
        <div className="may-failed">
          <p role="status">{text.failed}</p>
          <Button variant="outline" size="sm" onClick={() => void client.refetchQueries({ queryKey: query.queryKey })}>{text.retry}</Button>
        </div>
      ) : (
        <>
          <ul className="may">
            {reading.value.groups.map((group) => (
              <Rights key={group.id} group={group} labels={labels} initial={group.id === 'change' && member.id !== chart.viewer} />
            ))}
          </ul>
          <small className="muted">{text.at} <time dateTime={reading.value.asOf}>{fmt.dateTime(reading.value.asOf)}</time></small>
        </>
      )}
    </Part>
  )
}
