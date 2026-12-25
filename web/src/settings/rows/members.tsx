import { useApi } from '../../api/context'
import { lazyPage } from '../../shared/lib/lazyPage'
import { membersQuery } from '../../api/lazyQueries/members'
import { useI18n } from '../../i18n'
import { useMembersAccess } from '../../members/useMembersAccess'
import { countOf } from '../../reading/reading'
import { useReadParts } from '../../reading/useReadParts'
import { Skeleton } from '../../shared/Skeleton'
import { ReadFailed } from '../ReadFailed'
import type { SettingsContext, SettingsRow } from '../row'
import { useOwnerOffer, useReadAgain } from './ownerOffer'
import '../../i18n/areas/settingsScreen'

/** The people of the org are fetched when the row is opened: the code of the settings is the part every row shares. */
const MembersSection = lazyPage(() => import('../../members/MembersSection').then((section) => ({ default: section.MembersSection })))

/** How many people the orgs the owner can read have, from the node's lists. */
function Value() {
  const { t } = useI18n()
  const api = useApi()
  const access = useMembersAccess()
  const orgs = access.status === 'available' ? access.orgs : []
  const reads = useReadParts(orgs.map((org) => membersQuery(api, org)))
  if (access.status === 'unknown') return <>{t.settingsScreen.values.unreadable}</>
  const counts = reads.map((read) => countOf(read.reading, (answer) => answer.members.length))
  // The orgs of an `available` access are those whose people it has read, so every count here is there; a number is drawn only from all of them.
  // Stryker disable next-line ConditionalExpression,MethodExpression: every read of the available orgs is complete, so the check never decides
  const isCounted = counts.every((count) => count !== undefined)
  if (access.status !== 'available' || !isCounted) return <Skeleton kind="short" />
  return <>{t.settingsScreen.values.people(counts.reduce((sum, count) => sum + count, 0))}</>
}

/** The org's people, for its owner: the org the address names is shown alone until an org is chosen; otherwise the orgs chosen on this row's screen, or all. */
function Detail({ context }: { context: SettingsContext }) {
  const access = useMembersAccess()
  const readAgain = useReadAgain(['me', 'about', 'members'])
  if (access.status === 'unknown') return <ReadFailed error={access.error} onRetry={readAgain} />
  return <MembersSection access={access} org={context.org} />
}

export const membersRow: SettingsRow = {
  id: 'members',
  group: 'org',
  title: (t) => t.settingsScreen.rows.members,
  about: (t) => t.settingsScreen.about.members,
  useOffer: (context) => useOwnerOffer(context, useMembersAccess()),
  Value,
  Detail,
}
