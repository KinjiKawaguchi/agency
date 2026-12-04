import { Link } from '@tanstack/react-router'
import { useEffect } from 'react'
// reading-exception(2027-01-31, #1733): read with the query's own result, not yet through the reading type
import { useQuery } from '@tanstack/react-query'
import { useApi } from '../api/context'
import { meQuery } from '../api/queries'
import { useWaiting } from '../desk/useWaitingCount'
import { useI18n } from '../i18n'
import { Icon } from '../icons/Icon'
import { Face } from '../people/Face'
import { useMediaQuery } from '../shared/useMediaQuery'
import { useTheme } from '../theme/useTheme'
import type { Messages } from '../i18n/en'
import { NavBadge } from './NavBadge'
import { entryName, type NavCount } from './navCount'
import type { Group } from './navGroups'
import { useEntryCounts } from './useEntryCounts'
import { useMainMenu } from './useMainMenu'
import './shell.css'

/** The width below which the entries are a bar at the foot of the screen; from it they are a rail at the side. Width only, no device check. */
export const PHONE = '(max-width: 719px)'

/** The count an entry carries, if it has one: the inbox's requests and the settings' approvals. */
function countOf(group: Group, counts: ReturnType<typeof useEntryCounts>): NavCount | undefined {
  if (group.key === 'desk') return counts.inbox
  return group.key === 'settings' ? counts.approvals : undefined
}

function nameOf(group: Group, count: NavCount | undefined, t: Messages): string | undefined {
  if (count === undefined) return undefined
  const says = group.key === 'desk' ? { known: t.notices.requestsMark, unreadable: t.notices.requestsUnread } : { known: t.notices.devicesMark, unreadable: t.notices.devicesUnread }
  return entryName(group.label(t), count, says)
}

/** The viewer's face at the foot of the rail: it opens the account's row of the settings. */
export function AccountFace() {
  const api = useApi()
  const me = useQuery(meQuery(api)).data
  return me === undefined ? null : (
    <Link className="me-face" to="/settings" search={{ item: 'account' }} aria-label={me.account.label} title={me.account.label}>
      <Face label={me.account.label} kind="human" size="sm" />
    </Link>
  )
}

/**
 * The four entries of the main menu: a rail at the side from 720 px wide, a bar at the foot of the screen below it. An entry has its icon and its word and, for the two that
 * have one, a badge in a room that is kept whether or not there is a count, so that a count coming or going moves nothing.
 */
export function MainNav() {
  const { t } = useI18n()
  // The one place that applies the choice of color to the page; the settings row changes it.
  useTheme()
  const waiting = useWaiting()
  const counts = useEntryCounts()
  const { groups, current, pagesOf } = useMainMenu()
  const isPhone = useMediaQuery(PHONE)

  useEffect(() => {
    document.title = waiting.status === 'known' && waiting.count > 0 ? `(${waiting.count}) ${t.app.name}` : t.app.name
  }, [waiting, t.app.name])

  return (
    <div className="rail">
      <Link className="brand" to="/desk" aria-label={t.app.name}>
        <span className="brand-seal" aria-hidden="true" />
      </Link>
      <nav className="mainnav" aria-label={t.nav.label}>
        {groups.map((group) => {
          const count = countOf(group, counts)
          return (
            <Link
              key={group.key}
              to={pagesOf(group)[0]?.to /* shown-ok(route): a path */ ?? '/desk'}
              aria-current={group === current ? 'page' : undefined}
              aria-label={nameOf(group, count, t)}
            >
              <Icon name={group.icon} />
              <span className="mainnav-word">{group.label(t)}</span>
              {count === undefined ? null : <NavBadge count={count} />}
            </Link>
          )
        })}
      </nav>
      {isPhone ? null : <AccountFace />}
    </div>
  )
}
