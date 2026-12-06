import type { Messages } from '../i18n/en'
import type { IconName } from '../icons/names'

export type PagePath = '/desk' | '/overview' | '/org/{-$org}/{-$unit}' | '/tickets' | '/talk' | '/people' | '/evaluation' | '/live' | '/outcomes' | '/settings'

export interface Group {
  key: 'desk' | 'talk' | 'organization' | 'settings'
  icon: IconName
  /** The pages of the group, the one a click on the group opens first. */
  pages: ReadonlyArray<{ to: PagePath; label: (t: Messages) => string }>
  /** Addresses that belong to the entry and that its menu does not list: the page opens and the entry stays the current one. */
  unlisted: readonly PagePath[]
  label: (t: Messages) => string
}

/**
 * The main menu has four entries, in this order: the inbox, talk, the organization and settings. An entry is always there, also when the node cannot serve its
 * screen, which then says why. The pages that have no entry of their own yet (the older screens, until the unit page takes each one as a tab) are listed
 * in the menu of the organization.
 */
const DESK: Group = { key: 'desk', icon: 'inbox', label: (t) => t.nav.desk, pages: [{ to: '/desk', label: (t) => t.nav.desk }], unlisted: [] }
const TALK: Group = { key: 'talk', icon: 'chat', label: (t) => t.nav.talk, pages: [{ to: '/talk', label: (t) => t.nav.talk }], unlisted: [] }
const SETTINGS: Group = { key: 'settings', icon: 'settings', label: (t) => t.nav.settings, pages: [{ to: '/settings', label: (t) => t.nav.settings }], unlisted: [] }

/** A member the node hosts has two entries: their decisions, and their settings (the node never offers them talk). */
export const GUEST_GROUPS: readonly Group[] = [DESK, SETTINGS]

export const GROUPS: readonly Group[] = [
  DESK,
  TALK,
  {
    key: 'organization',
    icon: 'org',
    label: (t) => t.nav.organization,
    pages: [
      { to: '/org/{-$org}/{-$unit}', label: (t) => t.nav.org },
      { to: '/tickets', label: (t) => t.nav.tickets },
      { to: '/people', label: (t) => t.nav.people },
      { to: '/overview', label: (t) => t.nav.overview },
      { to: '/live', label: (t) => t.nav.live },
      { to: '/outcomes', label: (t) => t.nav.outcomes },
    ],
    unlisted: ['/evaluation'],
  },
  SETTINGS,
]

/** The address a menu page stands for: the page of a route with an optional part is on for the address without it, and for every address under it. */
const addressOf = (to: PagePath): string => to.replace('/{-$org}/{-$unit}', '')
export const isOn = (path: string, to: PagePath): boolean => path === addressOf(to) || path.startsWith(`${addressOf(to)}/`)
