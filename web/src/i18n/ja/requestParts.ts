// リクエストの見出しから開く部分の言葉。決めるメニュー、コメント、送る前の確認。
import type { Messages } from '../en'

export const requestParts: Messages['requestParts'] = {
  about: '決め方について',
  recommended: 'おすすめ',
  note: 'コメント',
  answer: '返信',
  thread: '説明と返信、古いものが上',
  commentsLabel: 'コメント、古いものが上',
  commentTo: (name) => `${name}へのコメント`,
  askDecide: (option) => `「${option}」に決めますか？`,
  askReplyWith: (option) => `「${option}」で返信しますか？`,
  askSend: 'この内容で送りますか？',
  isFinal: 'あとから取り消すことはできません。',
  aboutSending: '送り方について',
  howSent: 'このブラウザで署名して、チームのノードへ送ります。確認しないようにしたあとは、設定の「送信前に確認する」で戻せます。',
  skip: '次から確認しない',
  decidedOn: (option) => `「${option}」に決めました`,
  replied: '返信しました',
  commented: 'コメントしました',
  notDecidedOn: (option) => `「${option}」を送れませんでした`,
  notSent: '返信を送れませんでした',
  addedTo: '追加先',
}
