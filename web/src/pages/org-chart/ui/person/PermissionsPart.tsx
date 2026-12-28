import type { OrgChart } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { Part } from '@/shared/Part'
import { useTeamStates } from '@/teams/useTeams'
import { permissionItems, type PermissionItem } from './permissions'
import '@/i18n/areas/unitPerson'

/** The permissions of a member as short items: what they decide, sign and read. A person's role and what they read wait for the node to say their role. */
export function PermissionsPart({ org, chart, member }: { org: string; chart: OrgChart; member: OrgChart['members'][number] }) {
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
    <Part title={text.title} icon="shield">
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
