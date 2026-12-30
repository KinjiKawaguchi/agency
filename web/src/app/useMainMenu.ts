import { useRouterState } from '@tanstack/react-router'
import { useStanding } from '../guest/useStanding'
import { useIsLatencyShown } from '../shared/lib/trials'
import { GROUPS, GUEST_GROUPS, isOn, LATENCY, type Group } from './navGroups'

export interface MainMenu {
  groups: readonly Group[]
  /** The entry the page on screen belongs to. */
  current: Group | undefined
  pagesOf: (group: Group) => Group['pages']
}

/** The entries the viewer has and which of them they are on. */
export function useMainMenu(showsOfflineTabs: boolean): MainMenu {
  const standing = useStanding()
  const path = useRouterState({ select: (state) => state.location.pathname })
  const isLatencyShown = useIsLatencyShown()
  const pagesOf = (group: Group): Group['pages'] => group.pages
  // The phone keeps its destinations in sight while the node cannot answer. The routes still check standing.
  const groupsForLoading = showsOfflineTabs ? GROUPS : []
  const groups = standing.status === 'guest' ? GUEST_GROUPS : standing.status === 'loading' ? groupsForLoading : isLatencyShown ? [...GROUPS, LATENCY] : GROUPS
  const current = groups.find((group) => [...group.pages.map((page) => page.to /* shown-ok(route): a path */), ...group.others].some((to) => isOn(path, to)))
  return { groups, current, pagesOf }
}
