// 登録を解除する前の確認と、解除がどうなったかのことば。ボタンを押したとき、確認と一緒に読み込む(areas/deviceRemoval.ts)。
import type { Messages } from '../en'

export const deviceRemoval: Messages['deviceRemoval'] = {
  title: (label) => `${label}の登録を解除しますか?`,
  body: (label, code) => `${label}(照合コード ${code})は、二度と署名できなくなります。`,
  fromOrgs: (orgs) => `${orgs} での登録が解除されます。`,
  thisDevice: 'いま使っているブラウザです。登録を解除すると、このブラウザはこの鍵では署名できなくなり、この鍵をもう一度登録することもできません。そのあとブラウザは新しい鍵を作り、それは新しいブラウザとして登録する必要があります。',
  removedThis: 'このブラウザの登録を解除しました。このブラウザは新しい鍵を作りました。まだ登録されていません。このブラウザからまた決めるには、この画面で登録をリクエストしてください。',
  newKeyFailed: (reason) => `ブラウザやアプリの登録は解除しましたが、このブラウザは新しい鍵を作れませんでした: ${reason}`,
  confirm: 'このブラウザの登録を解除',
  cancel: 'キャンセル',
  removing: '解除しています…',
  removed: (label) => `${label}の登録を解除しました。二度と署名できません。`,
  queuedOther: (count, isAtLeast, label) => `ノードが預かっていて、まだチームに渡っていない決定が ${count} 件${isAtLeast ? '以上' : ''}あります。${label}で署名した決定は、登録を解除すると拒否されます。`,
  queuedHere: (count, isAtLeast) => `ノードが預かっていて、まだチームに渡っていない決定が ${count} 件${isAtLeast ? '以上' : ''}あります。このブラウザで決めた決定は、このブラウザの登録を解除すると拒否されます。`,
  signedBy: (count, isAtLeast, label) => `ノードが預かっていて、まだチームに渡っていない決定のうち、${label}で署名した決定が ${count} 件${isAtLeast ? '以上' : ''}あります。${label}の登録を解除すると、ノードはこれらを拒否します。`,
  signedHere: (count, isAtLeast) => `ノードが預かっていて、まだチームに渡っていない決定のうち、このブラウザで署名した決定が ${count} 件${isAtLeast ? '以上' : ''}あります。このブラウザの登録を解除すると、ノードはこれらを拒否します。`,
  notRecordedBy: (count, isAtLeast, label) => `ノードが預かっていて、まだチームに渡っていない決定のうち ${count} 件${isAtLeast ? '以上' : ''}は、署名したブラウザやアプリが記録されていません。${label}で署名した決定は、登録を解除すると拒否されます。`,
  notRecordedHere: (count, isAtLeast) => `ノードが預かっていて、まだチームに渡っていない決定のうち ${count} 件${isAtLeast ? '以上' : ''}は、署名したブラウザやアプリが記録されていません。このブラウザで決めた決定は、このブラウザの登録を解除すると拒否されます。`,
  removedFrom: (label, orgs) => `${label}の${orgs}での登録を解除しました。そこでは二度と署名できません。`,
  failed: 'ブラウザやアプリの登録を解除できませんでした。',
  handedOn: '組織の鍵のノードに渡しました。このノードが追いつくと、一覧に反映されます。',
  notKnown: 'ノードの答えが届かなかったため、登録を解除できたかどうか分かりません。一覧は、いまの状態を示しています。',
  pendingRoot: ['ここでは登録の解除をリクエストしました。組織の鍵のノードが署名すると有効になります。そのノードで ', ' を実行してください。'],
}
