// ページのあるリクエスト: ページが主な場所を占め、見出しにスレッド、ページへのコメント、決めるがまとまる。
import type { Messages } from '../en'

export const pagePlaces: Messages['pagePlaces'] = {
  tools: 'スレッド、ページへのコメント、決める',
  openDrawer: (messages, comments) => `スレッド（${messages}）とページへのコメント（${comments}）`,
  drawer: 'スレッドとページへのコメント',
  decideMenu: '決める',
  replyMenu: '返信する',
  pin: (number, heading) => `コメント ${number}: ${heading}`,
  commentLabel: 'コメント',
  commentAbout: (heading) => `「${heading}」について`,
  dropPlace: '箇所を外す',
  thread: (count) => (count === 0 ? 'スレッド' : `スレッド（${count}）`),
  comments: (count) => (count === 0 ? 'ページへのコメント' : `ページへのコメント（${count}）`),
  close: '閉じる',
  placeLabel: 'ページの箇所について',
  wholeRequest: 'リクエスト全体',
  pick: 'ページで箇所を選ぶ',
  stopPicking: '選ぶのをやめる',
  picking: 'ページの箇所を押してください。ページで Esc を押すとやめます。',
  show: 'ページで表示する',
  none: 'ページの箇所についてのコメントは、まだありません。書くときに箇所を選べます。',
  notInPage: '今のページにはない箇所です',
  recommends: (author, option) => `${author} のページは「${option}」を推奨しています。これだけでは決まりません。決めるのは、このブラウザで署名する、ここの「決める」だけです。`,
  recommendsMark: 'ページの推奨',
}
