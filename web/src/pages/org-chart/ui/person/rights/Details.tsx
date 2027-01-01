import { useId, useState } from 'react'
import { useQueryClient } from '@tanstack/react-query'
import type { ChartMember, OrgChart } from '@/api/clientApi'
import { useApi } from '@/api/context'
import { permissionsQuery } from '@/api/lazyQueries/permissions'
import { readAgain, useReadDetail } from '@/shared/reading'
import { useI18n } from '@/i18n'
import { Part } from '@/shared/Part'
import { Skeleton } from '@/shared/Skeleton'
import { Button } from '@/shared/ui/button'
import { RightsMark } from '../../marks'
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
  // stand-in-ok(index): only distinguishes retries in this visit's query keys
  const [attempt, setAttempt] = useState(0)
  const query = permissionsQuery(useApi(), { org, version, id, kind }, `${useId()}:${attempt}`)
  const { reading, failedAt, readAt } = useReadDetail(query)
  function retry() {
    // readAgain preserves a cached answer. After a failed refresh, start a fresh read without those permissions.
    if (reading.status === 'complete') setAttempt((n) => n + 1)
    else void readAgain(client, query.queryKey)
  }
  const labels = labelsOf(chart)
  const answer = reading.status === 'complete' && reading.refreshFailed === undefined && (failedAt === 0 || failedAt < readAt) ? reading.value : undefined
  const about = (
    <>
      {text.about}
      {answer?.groups.some((group) => group.units !== undefined) && <> {text.scopeHelp}</>}
      {answer?.groups.some((group) => group.id === 'org' && group.lines.length !== 0) && <> {text.directHelp}</>}
      {answer && <> {text.at} <time dateTime={answer.asOf}>{fmt.dateTime(answer.asOf)}</time></>}
    </>
  )
  return (
    <Part title={t.unitPerson.permissions.title} icon={<RightsMark />} about={about}>
      {reading.status === 'loading' ? <Skeleton kind="line" /> : answer === undefined ? (
        <div className="may-failed">
          <p role="status">{text.failed}</p>
          <Button variant="outline" size="sm" onClick={retry}>{text.retry}</Button>
        </div>
      ) : (
        <ul className="may">
          {answer.groups.map((group) => (
            <Rights key={group.id} group={group} labels={labels} initial={group.id === 'change' && member.id !== chart.viewer} />
          ))}
        </ul>
      )}
    </Part>
  )
}
