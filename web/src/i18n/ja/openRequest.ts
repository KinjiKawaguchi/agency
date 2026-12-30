// 開いたリクエストの見出しのボタンと、その下の行の言葉。
import type { Messages } from '../en'

export const openRequest: Messages['openRequest'] = {
  request: 'リクエスト',
  openInInbox: 'インボックスで開く',
  closeRequest: 'リクエストを閉じる',
  waiting: '返信待ち',
  decided: (choice) => `「${choice}」に決めました`,
  replied: '返信しました',
  choose: '選んで決める',
  tools: 'コメントと決定',
  addComment: (count) => (count === 0 ? 'コメントを付ける' : `コメントを付ける（${count}件）`),
  comments: (count) => (count === 0 ? 'コメント' : `コメント（${count}件）`),
  whole: 'このリクエストを全画面にする',
  leaveWhole: '元の大きさに戻す',
  commentMode: 'コメントモード',
  commentModeIsOn: 'コメントを付ける箇所を、ページの中で押してください。Esc を押すとやめます。',
  draftWaits: 'ここで選んだものや書いた言葉は、まだ送っていません。',
  insteadOf: (label) => `${label}の代理で返答します`,
  aboutInsteadOf: '代理の説明',
  whyInsteadOf: (label) => `${label}はAgencyで返答しないため、代理返答者のあなたに届いています。`,
  waitsFor: (who) => `${who}さんの返信待ちです`,
  waitsForOther: 'ほかのメンバーの返信待ちです',
  quoted: (words) => `「${words}」`,
  showWords: 'リクエストの中のこの言葉を見る',
}
