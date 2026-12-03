import { useApi } from '../../api/context'
import { orgDefinitionQuery } from '../../api/queries'
import { useRead } from '../../reading/useRead'
import { Skeleton } from '../../shared/Skeleton'

/**
 * A unit a plugin is attached to, by the name its org's definition gives it (with the org's name before it where the attachments are in more than one org): a bar while
 * the definition is read, and the unit's id, as the node gave it, where the definition could not be read or does not name it.
 */
export function UnitName({ org, unit, withOrg }: { org: string; unit: string; withOrg: boolean }) {
  const api = useApi()
  const definition = useRead(orgDefinitionQuery(api, org))
  if (definition.status === 'loading') return <Skeleton kind="short" />
  const read = definition.status === 'complete' ? definition.value : undefined
  const label = read?.units?.find((one) => one.id === unit)?.label ?? unit
  return <>{withOrg ? `${read?.label ?? org} / ${label}` : label}</>
}
