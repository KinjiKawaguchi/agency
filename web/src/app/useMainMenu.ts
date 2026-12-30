import { useRouterState } from '@tanstack/react-router'
import { useStanding } from '../guest/useStanding'
import { useIsLatencyShown } from '../shared/lib/trials'
import { GROUPS, GUEST_GROUPS, isOn, LATENCY, type Group } from './navGroups'

export interface MainMenu {
  groups: readonly Group[]
  /** The viewer has not been read yet, so only the destination links are shown. */
  linksOnly: boolean
  /** The entry the page on screen belongs to. */
  current: Group | undefined
  pagesOf: (group: Group) => Group['pages']
}

/** The entries the viewer has and which of them they are on. */
export function useMainMenu(isOffline: boolean): MainMenu {
  const standing = useStanding()
  const path = useRouterState({ select: (state) => state.location.pathname })
  const isLatencyShown = useIsLatencyShown()
  const pagesOf = (group: Group): Group['pages'] => group.pages
  // Keep the destinations in sight during an outage without starting reads for their submenus.
  const linksOnly = standing.status === 'loading' && isOffline
  const groupsForLoading = linksOnly ? GROUPS : []
  const groups = standing.status === 'guest' ? GUEST_GROUPS : standing.status === 'loading' ? groupsForLoading : isLatencyShown ? [...GROUPS, LATENCY] : GROUPS
  const current = groups.find((group) => [...group.pages.map((page) => page.to /* shown-ok(route): a path */), ...group.others].some((to) => isOn(path, to)))
  return { groups, linksOnly, current, pagesOf }
}
