import type { ComponentType } from 'react'
import type { Messages } from '@/i18n/en'
import type { IconName } from '@/icons/names'
import type { WebPushControl } from '@/pwa/useWebPush'

export type GroupId = 'account' | 'security' | 'connections' | 'org' | 'notices' | 'look'

/** What a row may need that more than one of the rows share: who the viewer is, and Web Push in this browser (read once). */
export interface SettingsContext {
  isMember: boolean
  /** The org the address names, for the rows that show one org at a time: where their choice starts. */
  org: string | undefined
  webPush: WebPushControl
}

/** Whether the viewer has a row: it is left out of the list until it is known, so that a row never shows and then goes. */
export type Offer = 'yes' | 'no' | 'loading'

/**
 * One row of the settings: what it is called, what it says of itself in the list, and what it opens to. A row is one file in `ui/rows/` and one line in `ui/rows/index.ts`;
 * nothing else of the screen names it.
 */
export interface SettingsRow {
  id: string
  /** Stands before its name, in the list and over the open page. */
  icon: IconName
  group: GroupId
  title: (t: Messages) => string
  /** The one line under the heading of the open row; a row that has nothing to say beyond its heading has none. */
  about?: (t: Messages) => string
  /** What stands before the title in the list instead of the icon, a decoration (the account's face): it says nothing a screen reader would miss. */
  Lead?: ComponentType
  /** A hook: whether the viewer has the row. */
  useOffer: (context: SettingsContext) => Offer
  /** What the row says of itself in the list: a value from the node, or a bar while it is read. */
  Value: ComponentType<{ context: SettingsContext }>
  Detail: ComponentType<{ context: SettingsContext }>
}

export const alwaysOffered = (): Offer => 'yes'
export const offeredToMembers = (context: SettingsContext): Offer => (context.isMember ? 'yes' : 'no')
