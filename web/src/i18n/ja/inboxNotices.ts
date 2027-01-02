// The frame over the list of the inbox: one line for each kind of thing that went wrong.
import type { Messages } from '../en'

export const inboxNotices: Messages['inboxNotices'] = {
  unsent: (count) => `${count} 件の返信を送信できませんでした`,
  unknown: (count) => `${count} 件の返信が、反映されたか分かりません`,
  show: '表示する',
  kinds: (count) => `${count} 種類のお知らせ`,
  moreKinds: (count) => `ほか ${count} 種類のお知らせ`,
  about: 'お知らせ',
}
