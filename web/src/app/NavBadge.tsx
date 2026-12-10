import { shownCount, type NavCount } from './navCount'

/**
 * The count an entry carries, in the room the entry keeps for it whether or not there is one, so that a badge coming or going shifts nothing: a placeholder of one
 * digit while it is asked (never a 0), the number when it is known and above 0 ("99+" above 99), a warning mark when it cannot be read, and nothing for a known 0 or
 * for a count the node does not keep.
 * The badge is a picture: what it says is in the name of the entry (see `entryName`).
 */
export function NavBadge({ count }: { count: NavCount }) {
  return <span className="nav-slot">{badgeOf(count)}</span>
}

function badgeOf(count: NavCount) {
  if (count.status === 'loading') return <span className="nav-count skeleton-count" aria-hidden="true" />
  if (count.status === 'unreadable') return <span className="nav-count nav-unreadable" aria-hidden="true" />
  if (count.status === 'none') return null
  return count.count > 0 ? <span className="nav-count" aria-hidden="true">{shownCount(count.count)}</span> : null
}
