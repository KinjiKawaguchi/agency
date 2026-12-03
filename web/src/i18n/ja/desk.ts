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
    addDevice: (label, member) => `${member} のブラウザやアプリ「${label}」の追加`,
    removeDevice: (device, member) => `${member} のブラウザやアプリ ${device} の取り外し`,
    command: ['まとめて署名するには、組織の鍵のノードで ', ' を実行してください。'],
  },
  recovery: {
    label: '組織の鍵の復旧',
    started: (org) => `${org} の組織の鍵の復旧が始まりました。`,
    startedTakingEffect: (org, time) => `${org} の組織の鍵の復旧が始まりました。${time} に有効になります。`,
    ifNotYou: '心当たりがないときは、組織の鍵のノードで取り消してください:',
    cancelByName: ['心当たりがないときは、組織の鍵のノードで、この組織を指定して ', ' を実行し、取り消してください。'],
    underway: (org) => `${org} の組織の鍵の復旧が進んでいます。`,
    underwayTakingEffect: (org, time) => `${org} の組織の鍵の復旧が進んでいます。${time} に有効になります。`,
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
      newer: 'このタスクには、より新しい決定がすでに適用されています。',
    },
    // チームのノードが新しいタスクを断ったときの言葉。
    ticketRefusals: {
      harness: 'このチームのボードは、ここからはタスクを受け付けません。',
      owner: 'このタスクを作れるのは、このチームの既定の回答者だけです。',
    },
  },
  recent: {
    chose: (choice) => `「${choice}」を選びました。`,
    answeredFor: (label) => `${label} の代理回答をしました。`,
    underMinute: '1 分以内',
    refusedDetail: (reason) => `チームのノードが受け付けませんでした: ${reason}`,
    // タスクの優先度を決める決定: 依頼への回答ではないので、記録には決めた内容を書く。
    priorityNames: { highest: '最優先', high: '高', medium: '中', low: '低', deferred: '後回し' },
    prioritySet: (ticket, priority) => `${ticket} の優先度を「${priority}」にしました。`,
    priorityCleared: (ticket) => `${ticket} の優先度を外しました。`,
    // タスクを作る決定: 依頼への回答ではないので、記録には頼んだ内容を書く。
    newTicket: '新しいタスク。',
    newTicketWith: (priority) => `新しいタスク、優先度「${priority}」。`,
    unavailable: (reason) => `最近の決定を読み込めませんでした: ${reason}`,
  },
  paper: {
    noteLabelOpen: '答え',
    needAnswer: '選択肢を選ぶか、答えを書いてください。',
    needDecision: '判断を書いてください。',
    sendFailed: (reason) => `送れませんでした: ${reason}`,
    cannotSign: {
      prompt: '決めたりコメントしたりするには、このブラウザを追加してください。書いた内容は残してあります。',
      add: 'このブラウザを追加',
      unsupported: 'このブラウザでは、決定に署名する鍵を作れません。最新の Chrome、Safari、Firefox で、HTTPS で開いてください。書いた内容は残してあります。',
    },
    refused: (reason) => `チームのノードが決定を受け付けませんでした: ${reason}`,
  },
}
