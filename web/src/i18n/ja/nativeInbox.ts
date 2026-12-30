import type { nativeInbox as english } from '../en/nativeInbox'

export const nativeInbox: typeof english = {
  confirm: {
    commentOnly: 'コメントだけを送ります。',
    note: (text) => `補足: ${text}`,
    hint: 'このブラウザで署名してから、チームのノードへ送ります。署名のあとは取り消せません。この確認は、下で表示しないことを選ぶまで、決めるたびに出ます。',
  },
  thread: {
    label: '説明と返信、新しいものが上',
    writing: '返信を書いています…',
    jumpToFirst: '最初の説明へ ↓',
  },
  box: {
    commentLabel: (from) => `コメント（任意）。質問も、ここに書きます。決めずに送ると、${from} に届き、返信を待ちます。決めるときに書くと、補足になります。`,
    needOption: '決めるには、選択肢を選んでください。',
    overLimit: (most, over) => `コメントは ${most} 文字までです。${over} 文字超えています。`,
  },
  settings: {
    title: '決める前の確認',
    on: '表示する',
    off: '表示しない',
    label: '決める前に、確認の画面を出す',
    onNote: '「決める」を押すと、確認の画面が出ます。',
    offNote: '「決める」を押した瞬間に、署名して送ります。ただし、書き直された説明を読んだあとは、この設定にかかわらず確認が出ます。',
    hint: '署名のあとは取り消せません。インボックスで確認の画面の「次回から、この確認を表示しない（設定でいつでも戻せます）」を入れると、ここがオフになります。',
  },
}
