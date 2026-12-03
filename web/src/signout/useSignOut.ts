import { useApi } from '../api/context'
import type { About } from '../api/clientApi'
import { aboutQuery } from '../api/queries'
import { useRead } from '../reading/useRead'

/** Where Access ends the sign-in of a host it protects: the same path on every such host. */
export const ACCESS_SIGN_OUT = '/cdn-cgi/access/logout'

/** The sign-out of the page: not answered yet, none to draw, or where it leads. */
export type SignOut = { status: 'unknown' } | { status: 'none' } | { status: 'at'; href: string }

/**
 * An address the page will follow: a path of this host, or an `https` address. The node checks what it says, and a page does not take a link on trust:
 * anything else (a `javascript:` address, `http`, a path with a second slash that leads to another host) is not a sign-out.
 */
const isFollowable = (place: string): boolean => (/^\/(?![/\\])/.test(place) || /^https:\/\/[^\s/]/.test(place)) && ![...place].some((one) => one < ' ' || one === '\u007f')

/**
 * Where a person signs out, as the node says it. A node that lists `signOut` gives the place, or leaves it out when it has none: then no sign-out is drawn. A node that
 * does not list it cannot say, and the page draws the path of Access, as it did before the node could say. So does a page the node refuses to tell (the person a claim is
 * refused to, for one, may not read `about` either): it cannot say, so the way out the page had stays. While the node has not answered yet nothing is drawn.
 */
export function signOutOf(about: About): SignOut {
  if (!about.capabilities.includes('signOut')) return { status: 'at', href: ACCESS_SIGN_OUT }
  return about.signOut !== undefined && isFollowable(about.signOut) ? { status: 'at', href: about.signOut } : { status: 'none' }
}

/** The node is asked only when `enabled`: a page that has no sign-out to draw (for the moment) asks nothing of it. */
export function useSignOut(enabled: boolean): SignOut {
  const api = useApi()
  // The read of `aboutQuery` (the same key, so the node is asked once), given as the reading type takes it: the key as the list it keeps, not the tuple the options type it by.
  const about = useRead({ queryKey: [...aboutQuery(api).queryKey], queryFn: () => api.about(), enabled })
  if (about.status === 'complete') return signOutOf(about.value)
  return about.status === 'unreadable' ? { status: 'at', href: ACCESS_SIGN_OUT } : { status: 'unknown' }
}
