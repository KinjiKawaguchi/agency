import type { ComponentType } from 'react'
import type { Messages } from '@/i18n/en'
import type { IconName } from '@/icons/names'

/** What every row may need: who the viewer is, and the org the address names, for the rows that show one org at a time (where their choice starts). */
export interface RowContext {
  isMember: boolean
  org: string | undefined
}

/** Whether the viewer has a row: it is left out of the list until it is known, so that a row never shows and then goes. */
export type Offer = 'yes' | 'no' | 'loading'

/**
 * One page of an entry of the main menu that has several: what it is called and what it opens to. It stands in the menu under the entry, and in a list where the menu has no room for it.
 * A page is one file of its entry's folder and one line in that folder's list of rows; nothing else names it.
 */
export interface PageRow<Context extends RowContext = RowContext> {
  id: string
  /** Stands before its name, in the menu, in the list and over the open page. */
  icon: IconName
  title: (t: Messages) => string
  /** The menu's word for a title longer than its row. */
  short?: (t: Messages) => string
  /** What the mark beside the heading of the open page says; a page that has nothing to say beyond its heading has none. */
  about?: (t: Messages) => string
  /** A hook: whether the viewer has the page. It needs no more than every row may need, so that the menu can ask it too. */
  useOffer: (context: RowContext) => Offer
  Detail: ComponentType<{ context: Context }>
}

export const alwaysOffered = (): Offer => 'yes'
export const offeredToMembers = (context: RowContext): Offer => (context.isMember ? 'yes' : 'no')
