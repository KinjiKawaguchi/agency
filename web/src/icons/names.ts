// The names of the icons of the set (design/icons), apart from the file that draws them: the catalogs of words are keyed by them and must not carry the file with them.
// `seal`, `comment`, `resend` and `discard` are in the file and are not adopted: the controls they would stand for stay word buttons.

export const ICON_NAMES = [
  'search', 'filter', 'sort', 'add', 'close', 'back', 'undo', 'open', 'more', 'send', 'mic', 'chat', 'inbox', 'one-by-one', 'org', 'org-chart', 'settings',
  'edit', 'remove', 'refresh', 'copy', 'link', 'bell', 'check', 'lock', 'person', 'agent', 'clock', 'plug', 'key', 'key-revoked',
  'dock', 'float', 'minimize', 'up',
  'display', 'devices', 'home', 'people', 'history', 'shield', 'info', 'leave', 'code', 'latency', 'quota', 'browser',
  'person-add', 'person-check', 'joined', 'mail', 'not-joined', 'outside',
  'reply', 'sign', 'stand-in', 'handled', 'newest',
  'head',
  'activity', 'tasks', 'target', 'budget', 'results', 'timeline',
  'whole', 'unwhole', 'point',
  'subscription', 'permissions', 'view',
] as const
export type IconName = (typeof ICON_NAMES)[number]

/**
 * The icons that the script every page loads draws itself: the menu, the lines over a page and the inbox's skeleton. Their drawings are in that script; those of the others are in a file of their own,
 * which comes with the pages (pageIcons.ts). A test holds the list to what that script's files name.
 */
export const FRAME_ICONS: readonly IconName[] = ['search', 'filter', 'sort', 'open', 'chat', 'inbox', 'org', 'settings', 'refresh', 'copy', 'person', 'clock', 'plug', 'dock', 'latency', 'reply', 'sign']

/** The icon of talking to an agent, by its name in the file. The catalog's words are keyed by it from here, since the glossary's check of the English words refuses that name as a word on a screen. */
export const TALK_ICON = 'chat' as const

/** Drawn in the file and not adopted by the owner. */
export const NOT_ADOPTED = ['seal', 'comment', 'resend', 'discard'] as const

/** What a person or an agent is doing: working, idle, or not running. */
export const STATE_KINDS = ['working', 'idle', 'away'] as const
export type StateKind = (typeof STATE_KINDS)[number]

export const iconId = (name: IconName): string => `i-${name}`
export const stateId = (kind: StateKind): string => `state-${kind}`
