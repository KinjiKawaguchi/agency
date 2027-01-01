import { lazy, Suspense } from 'react'
import { useApi } from '@/api/context'
import { meQuery } from '@/api/queries'
import { guestOf } from '@/entities/viewer'
import { useCapability, useRead } from '@/shared/reading'
import { askAgain } from '@/shared/lib/loading'
import { Skeleton } from '@/shared/Skeleton'
import type { OrgChart } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { Part } from '@/shared/Part'
import { useTeamStates } from '@/entities/team'
import { RightsMark } from '../marks'
import { permissionItems, type PermissionItem } from './permissions'
import '@/i18n/areas/unitPerson'

const Details = lazy(() => askAgain(() => import('./rights/Details')))
interface Props { org: string; chart: OrgChart; member: OrgChart['members'][number] }

export function PermissionsPart(props: Props) {
  const me = useRead(meQuery(useApi()))
  const viewer = me.status === 'complete' && me.refreshFailed === undefined ? me.value : undefined
  const owner = viewer !== undefined && guestOf(viewer) === undefined && viewer.orgs.some((o) => o.id === props.org && o.isRoot)
  const offered = useCapability('orgPermissions', { enabled: owner })
  if (viewer === undefined) return null
  if (!owner) return <Summary {...props} />
  if (offered.status !== 'complete' || offered.refreshFailed !== undefined) return null
  if (!offered.value) return <Summary {...props} />
  const { org, member, chart } = props
  return (
    <Suspense fallback={<Skeleton kind="line" />}>
      <Details key={JSON.stringify([org, member.kind, member.id, chart.version])} chart={chart} member={member} />
    </Suspense>
  )
}

/** The short summary on nodes without the owner read. */
function Summary({ org, chart, member }: Props) {
  const { t } = useI18n()
  const text = t.unitPerson.permissions
  const { orgs } = useTeamStates()
  const isRootNode = orgs.find(({ org: ref }) => ref.id === org)?.org.isRoot === true
  const items = permissionItems({ kind: member.kind, isViewer: chart.viewer === member.id, isRootNode })
  const value: Record<PermissionItem, string> = {
    decides: member.kind === 'agent' ? text.none : text.addressedToThem,
    signs: text.holdsNoKey,
    reads: text.ownTeam,
    orgChanges: text.rootKeyHere,
  }
  return (
    <Part title={text.title} icon={<RightsMark />}>
      <ul className="person-rows">
        {items.map((item) => (
          <li key={item} className="person-row">
            <span>{text.line(text[item], value[item])}</span>
          </li>
        ))}
      </ul>
    </Part>
  )
}
