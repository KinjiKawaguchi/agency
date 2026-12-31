import { useApi } from '../../api/context'
import type { OrgDefinition } from '../../api/clientApi'
import { orgDefinitionQuery } from '../../api/queries'
import { useReadParts } from '@/shared/reading'
import { namesOf, type HeldNames } from './names'

/**
 * The names and present values the held changes refer to, from the definition of each org that holds one: read once for all the screens that word a held change (a read is shared by
 * its key), and only for orgs that have a change. Nothing is read for none.
 */
export function useHeldNames(changes: readonly { org: string }[]): HeldNames {
  const api = useApi()
  const orgs = [...new Set(changes.map((change) => change.org))].sort()
  const parts = useReadParts(orgs.map((org) => orgDefinitionQuery(api, org)))
  const read = new Map<string, OrgDefinition>()
  const reading = new Set<string>()
  parts.forEach((part, at) => {
    const org = orgs[at]
    if (org === undefined) return
    if (part.reading.status === 'complete') read.set(org, part.reading.value)
    else if (part.reading.status === 'loading') reading.add(org)
  })
  return namesOf(read, reading)
}
