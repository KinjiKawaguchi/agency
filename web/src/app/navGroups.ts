import type { Messages } from '../i18n/en'
import type { IconName } from '../icons/names'

export type PagePath = '/desk' | '/org/{-$org}/{-$unit}' | '/talk' | '/settings' | '/latency'

export interface Group {
  key: 'desk' | 'talk' | 'organization' | 'settings' | 'latency'
  icon: IconName
  /** The page a click on the entry opens. */
  pages: ReadonlyArray<{ to: PagePath; label: (t: Messages) => string }>
  /** Pages that belong to the entry and have no menu item: the entry is the current one on them. */
  others: readonly PagePath[]
  label: (t: Messages) => string
}

/**
 * The main menu has four entries, in this order: the inbox, talk, the organization and settings. An entry is always there, also when the node cannot serve its
 * screen, which then says why. An entry opens one page; the organization and the settings have more, which
 * stand under the entry while it is open (`MainNav`). Who asks for it in the developer's settings has a fifth, the latency.
 */
const DESK: Group = { key: 'desk', icon: 'inbox', label: (t) => t.nav.desk, pages: [{ to: '/desk', label: (t) => t.nav.desk }], others: [] }
const TALK: Group = { key: 'talk', icon: 'chat', label: (t) => t.nav.talk, pages: [{ to: '/talk', label: (t) => t.nav.talk }], others: [] }
const SETTINGS: Group = { key: 'settings', icon: 'settings', label: (t) => t.nav.settings, pages: [{ to: '/settings', label: (t) => t.nav.settings }], others: [] }

/** A member the node hosts has two entries: their decisions, and their settings (the node never offers them talk). */
export const GUEST_GROUPS: readonly Group[] = [DESK, SETTINGS]

export const GROUPS: readonly Group[] = [
  DESK,
  TALK,
  {
    key: 'organization',
    icon: 'org',
    label: (t) => t.nav.organization,
    pages: [{ to: '/org/{-$org}/{-$unit}', label: (t) => t.nav.org }],
    others: [],
  },
  SETTINGS,
]

/** For developers: what was measured. */
export const LATENCY: Group = { key: 'latency', icon: 'latency', label: (t) => t.nav.latency, pages: [{ to: '/latency', label: (t) => t.nav.latency }], others: [] }

/** The address a menu page stands for: the page of a route with an optional part is on for the address without it, and for every address under it. */
const addressOf = (to: PagePath): string => to.replace('/{-$org}/{-$unit}', '')
export const isOn = (path: string, to: PagePath): boolean => path === addressOf(to) || path.startsWith(`${addressOf(to)}/`)
