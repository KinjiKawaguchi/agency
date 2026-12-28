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
export function useMainMenu(): MainMenu {
  const standing = useStanding()
  const path = useRouterState({ select: (state) => state.location.pathname })
  const isLatencyShown = useIsLatencyShown()
  const pagesOf = (group: Group): Group['pages'] => group.pages
  // Until the node has said who the viewer is, no entry is shown: a guest is not offered the owner's pages for a moment.
  const groups = standing.status === 'guest' ? GUEST_GROUPS : standing.status === 'loading' ? [] : isLatencyShown ? [...GROUPS, LATENCY] : GROUPS
  const current = groups.find((group) => [...group.pages.map((page) => page.to /* shown-ok(route): a path */), ...group.others].some((to) => isOn(path, to)))
  return { groups, current, pagesOf }
}
