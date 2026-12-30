// 開いたリクエストのコメントと、ページの箇所についての言葉。
import type { Messages } from '../en'

export const pagePlaces: Messages['pagePlaces'] = {
  drawer: 'コメント',
  noComments: 'まだコメントはありません',
  pin: (count, heading) => `「${heading}」へのコメント ${count}件`,
  commentLabel: 'コメント',
  quoteSelection: '選んだ文にコメント',
  removeQuote: '引用を外す',
  commentCustody: 'コメントを送れるブラウザやアプリについて',
  commentUnavailable: 'このブラウザではコメントを送れません。',
  commentReaches: (from) => `決めずに送ると、${from} に届き、返信を待ちます。`,
  commentAbout: (heading) => `「${heading}」について`,
  dropPlace: '箇所を外す',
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
