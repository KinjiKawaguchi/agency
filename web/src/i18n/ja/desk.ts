// The decision desk.
import type { Messages } from '../en'
import { inbox } from './inbox'

export const desk: Messages['desk'] = {
  rootChanges: {
    label: '組織の鍵の署名を待っている変更',
    title: (count) => `組織の鍵の署名を待っている変更が ${count} 件あります。`,
    item: (what, org, when) => `${what}（${org}、${when}にリクエスト）`,
    unknownChange: 'この画面では説明できない変更',
    addMember: (label, member) => `組織のメンバー ${label}（${member}）の追加`,
    addDevice: (label, member) => `${member} の端末「${label}」の追加`,
    removeDevice: (device, member) => `${member} の端末 ${device} の削除`,
    command: ['まとめて署名するには、組織の鍵のノードで ', ' を実行してください。'],
  },
  recovery: {
    label: '組織の鍵の回復',
    started: (org) => `${org} の組織の鍵の回復が始まりました。`,
    startedTakingEffect: (org, time) => `${org} の組織の鍵の回復が始まりました。${time} に有効になります。`,
    ifNotYou: '心当たりがないときは、組織の鍵のノードで取り消してください:',
    cancelByName: ['心当たりがないときは、組織の鍵のノードで、この組織を指定して ', ' を実行し、取り消してください。'],
    underway: (org) => `${org} の組織の鍵の回復が進んでいます。`,
    underwayTakingEffect: (org, time) => `${org} の組織の鍵の回復が進んでいます。${time} に有効になります。`,
    ownerCanCancel: '取り消せるのは、その組織の鍵のノードの管理者です。',
    newRootKey: (fingerprint) => `新しい組織の鍵: ${fingerprint}`,
    replacesRecoveryKey: 'リカバリーキーも取り替えます。',
  },
  inbox,
  pile: {
    scope: {
      only: (label) => `${label} だけを表示しています。`,
      unheld: (team) => `チーム「${team}」はありません。すべてのチームを表示しています。`,
      all: 'すべてのチームを表示',
    },
    answerFor: (label) => `${label} の代理回答`,
    showMore: (count) => `あと ${count} 件を表示`,
  },
  tray: {
    title: '送信中の決定',
    titleMessages: '送信中のメッセージ',
    titleBoth: '送信中の決定とメッセージ',
    sending: '送信中…',
    retrying: (retry: string | null) => `まだ送れていません。${retry === null ? 'まもなく再送します。' : `次の再送は ${retry} です。`}`,
    failed: (reason: string) => `送れませんでした: ${reason}`,
    sendAgain: 'もう一度送る',
    sendAgainFor: (title: string) => `もう一度送る: ${title}`,
    discard: '破棄',
    discardFor: (title: string) => `破棄: ${title}`,
    discardNote: '破棄すると、書いた内容つきでリクエストが山に戻ります。',
    discardMessageNote: '破棄すると、メッセージは会話に戻り、書き直せます。',
    more: (count: number) => `ほか ${count} 件`,
    // チームのノードが優先度を断ったときの言葉(この画面の言葉で)。
    priorityRefusals: {
      harness: 'このチームは、まだ優先度を受け付けません。',
      owner: '優先度を決められるのは、チームの既定の回答者だけです。',
      newer: 'このチケットには、より新しい決定がすでに適用されています。',
    },
  },
  recent: {
    states: { applied: '反映済み', delivered: '届きました', queued: '保存済み・未配達', refused: '断られました' },
    chose: (choice) => `「${choice}」を選びました。`,
    answeredFor: (label) => `${label} の代理回答をしました。`,
    queuedDetail: (attempts, retry) =>
      `${attempts === 0 ? 'まだ届いていません。' : `${attempts} 回試しました。`}${retry === null ? 'まもなく再送します。' : `次の再送は ${retry} です。`}`,
    underMinute: '1 分以内',
    lastError: (reason) => `直近のエラー: ${reason}`,
    refusedDetail: (reason) => `チームのノードが受け付けませんでした: ${reason}`,
    // チケットの優先度を決める決定: 依頼への回答ではないので、記録には決めた内容を書く。
    priorityNames: { highest: '最優先', high: '高', medium: '中', low: '低', deferred: '後回し' },
    prioritySet: (ticket, priority) => `${ticket} の優先度を「${priority}」にしました。`,
    priorityCleared: (ticket) => `${ticket} の優先度を外しました。`,
    unavailable: (reason) => `最近の決定を読み込めませんでした: ${reason}`,
  },
  paper: {
    noteLabelOpen: '答え',
    sending: '送信中…',
    needAnswer: '選択肢を選ぶか、答えを書いてください。',
    needDecision: '判断を書いてください。',
    sendFailed: (reason) => `送れませんでした: ${reason}`,
    cannotSign: {
      prompt: '決めたりコメントしたりするには、この端末を追加してください。書いた内容は残してあります。',
      add: 'この端末を追加',
      unsupported: 'このブラウザでは、決定に署名する鍵を作れません。最新の Chrome、Safari、Firefox で、HTTPS で開いてください。書いた内容は残してあります。',
    },
    refused: (reason) => `チームのノードが決定を受け付けませんでした: ${reason}`,
  },
}
