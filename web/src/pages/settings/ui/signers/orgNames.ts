import type { Me } from '@/api/clientApi'
import { useApi } from '@/api/context'
import { meQuery } from '@/api/queries'
import { completeOf } from '@/reading/reading'
import { useRead } from '@/reading/useRead'

/** Only for display. A name shared by two orgs still needs its id to identify the one in the confirmation. */
export function orgNames(me: Me | undefined) {
  const name = (id: string): string => {
    const label = me?.orgs.find((one) => one.id === id)?.label
    if (!label) return id
    return me?.orgs.some((one) => one.id !== id && one.label === label) ? `${label} (${id})` : label
  }
  return { name, names: (orgs: readonly string[]) => orgs.map(name).join(', ') }
}

/** Approval and registration read the viewer to name each affected organization. */
export function useOrgNames() {
  const me = useRead(meQuery(useApi()))
  return orgNames(completeOf(me))
}

/** The app already reads the viewer. A row observes that answer without fetching it or starting another poll. */
export function useRowNames() {
  const me = useRead({ ...meQuery(useApi()), enabled: false })
  return orgNames(completeOf(me))
}
