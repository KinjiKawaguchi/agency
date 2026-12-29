// 開いたリクエストの見出しのボタンと、コメントや決める欄の言葉。
import type { Messages } from '../en'

export const openRequest: Messages['openRequest'] = {
  tools: 'コメントと決定',
  addComment: (count) => (count === 0 ? 'コメントを付ける' : `コメントを付ける（${count}件）`),
  comments: (count) => (count === 0 ? 'コメント' : `コメント（${count}件）`),
  draftWaits: 'ここで選んだものや書いた言葉は、まだ送っていません。',
  required: '必須',
  about: '決め方について',
  quoted: (words) => `「${words}」`,
  commentsLabel: 'コメント、新しいものが上',
}
