import { lazyPage } from '@/shared/lib/lazyPage'
import { useMembersAccess } from '../members/useMembersAccess'
import { ReadFailed, useOwnerOffer, useReadAgain, type PageRow, type RowContext } from '@/widgets/page-rows'
import '@/i18n/areas/orgPages'
import '@/i18n/areas/settingsScreen'

/** The people of the org are fetched when the page is opened: the code of the org's pages is the part every page shares. */
const MembersSection = lazyPage(() => import('../members/MembersSection').then((section) => ({ default: section.MembersSection })))

/** The org's people, for its owner: the org the address names is shown alone until an org is chosen; otherwise the orgs chosen on this page, or all. */
function Detail({ context }: { context: RowContext }) {
  const access = useMembersAccess()
  const readAgain = useReadAgain(['me', 'about', 'members'])
  if (access.status === 'unknown') return <ReadFailed error={access.error} onRetry={readAgain} />
  return <MembersSection access={access} org={context.org} />
}

export const membersRow: PageRow = {
  id: 'members',
  icon: 'people',
  title: (t) => t.orgPages.members,
  about: (t) => t.settingsScreen.about.members,
  useOffer: (context) => useOwnerOffer(context, useMembersAccess()),
  Detail,
}
