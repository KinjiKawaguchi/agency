// 開いたリクエストの見出しのボタンと、コメントや決める欄の言葉。
import type { Messages } from '../en'

export const openRequest: Messages['openRequest'] = {
  tools: 'コメントと決定',
  addComment: (count) => (count === 0 ? 'コメントを付ける' : `コメントを付ける（${count}件）`),
  comments: (count) => (count === 0 ? 'コメント' : `コメント（${count}件）`),
  whole: 'このリクエストを全画面にする',
  leaveWhole: '元の大きさに戻す',
  commentMode: 'コメントモード',
  commentModeIsOn: 'コメントを付ける箇所を、ページの中で押してください。Esc を押すとやめます。',
  draftWaits: 'ここで選んだものや書いた言葉は、まだ送っていません。',
  required: '必須',
  about: '決め方について',
  quoted: (words) => `「${words}」`,
  showWords: 'リクエストの中のこの言葉を見る',
  commentsLabel: 'コメント、新しいものが上',
}
