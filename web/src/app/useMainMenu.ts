import { useRouterState } from '@tanstack/react-router'
import { useOutcomesAccess } from '../units/tabs/results/useOutcomesAccess'
import { useStanding } from '../guest/useStanding'
import { useTicketsAccess } from '../units/tabs/tasks/useTicketsAccess'
import { GROUPS, GUEST_GROUPS, isOn, type Group, type PagePath } from './navGroups'

export interface MainMenu {
  groups: readonly Group[]
  /** The entry the page on screen belongs to. */
  current: Group | undefined
  pagesOf: (group: Group) => Group['pages']
}

/** The entries the viewer has and which of them they are on: the rail or tab bar and the menu of the organization read the same answer. */
export function useMainMenu(): MainMenu {
  const standing = useStanding()
  const path = useRouterState({ select: (state) => state.location.pathname })
  const outcomes = useOutcomesAccess()
  const tickets = useTicketsAccess()
  // An owner's page is in the menu only once the owner's read has answered: no entry while it is read, and none for anyone else.
  const isShown = (page: PagePath): boolean => {
    if (page === '/outcomes') return outcomes.status === 'available'
    if (page === '/tickets') return tickets.status === 'available'
    return true
  }
  const pagesOf = (group: Group): Group['pages'] => group.pages.filter((page) => isShown(page.to /* shown-ok(route): a path */))
  // Until the node has said who the viewer is, no entry is shown: a guest is not offered the owner's pages for a moment.
  const groups = standing.status === 'guest' ? GUEST_GROUPS : standing.status === 'loading' ? [] : GROUPS
  const current = groups.find((group) => [...pagesOf(group).map((page) => page.to), ...group.unlisted].some((to) => isOn(path, to /* shown-ok(route): a path */)))
  return { groups, current, pagesOf }
}
