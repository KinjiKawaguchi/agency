import type { WebPushControl } from '@/shared/web-push'
import type { PageRow, RowContext } from '@/widgets/page-rows'

/** What a page of the settings may need: also Web Push in this browser, read once for the pages that show it and the cards that speak of it. */
export interface SettingsContext extends RowContext {
  webPush: WebPushControl
}

export type SettingsRow = PageRow<SettingsContext>

/** How many browsers and apps wait to be approved, and how that is said: the count the entry of the settings carries, read by the main menu. */
export interface Approvals {
  count: number
  label: string
}
