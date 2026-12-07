// Changes held for the signature of the root key. A file of its own with no runtime import, as en/rootChanges.ts.
import type { Messages } from '../en'

export const rootChanges: Messages['desk']['rootChanges'] = {
  label: '組織の鍵の署名を待っている変更',
  title: (count) => `組織の鍵の署名を待っている変更が ${count} 件あります。`,
  item: (what, org, when) => `${what}（${org}、${when}にリクエスト）`,
  unknownChange: 'この画面では説明できない変更',
  addMember: (label, member) => `組織のメンバー ${label}（${member}）の追加`,
  addDevice: (label, member) => `${member} のブラウザやアプリ「${label}」の追加`,
  removeDevice: (device, member) => `${member} のブラウザやアプリ ${device} の取り外し`,
  renameDevice: (device, label, member) => `${member} のブラウザやアプリ ${device} の名前を「${label}」に変える`,
  command: ['まとめて署名するには、組織の鍵のノードで ', ' を実行してください。'],
}
